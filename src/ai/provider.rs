use crate::config::Settings;
use anyhow::{bail, Context, Result};
use reqwest::Client;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone)]
pub struct Backend {
    pub name: String,
    pub api_key: String,
    pub base_url: String,
    pub model: String,
    pub vision_model: String,
    pub stt_model: String,
    pub timeout: u64,
    pub alt_models: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RewriteResult {
    pub intent: String,
    pub language: String,
    pub tone: String,
    pub meaning: String,
    pub rewritten_text: String,
    pub alternatives: Vec<Alternative>,
    pub suggestion: String,
    pub _backend: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Alternative {
    pub style: String,
    pub text: String,
}

#[derive(Debug, Serialize)]
struct ChatRequest<'a> {
    model: &'a str,
    temperature: f32,
    messages: Vec<Message<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    response_format: Option<ResponseFormat>,
}

#[derive(Debug, Serialize, Clone)]
struct Message<'a> {
    role: &'a str,
    content: &'a str,
}

#[derive(Debug, Serialize)]
struct ResponseFormat {
    r#type: &'static str,
}

#[derive(Debug, Deserialize)]
struct ChatResponse {
    choices: Vec<Choice>,
}

#[derive(Debug, Deserialize)]
struct Choice {
    message: MessageContent,
}

#[derive(Debug, Deserialize)]
struct MessageContent {
    content: String,
}

pub struct LLMProvider {
    backends: Vec<Backend>,
    client: Client,
}

impl LLMProvider {
    pub fn from_settings(settings: &Settings) -> Self {
        let mut backends: Vec<Backend> = Vec::new();

        if let Some(key) = &settings.groq_api_key {
            backends.push(Backend {
                name: "groq".to_string(),
                api_key: key.clone(),
                base_url: settings.groq_base_url.clone(),
                model: settings.groq_model.clone(),
                vision_model: settings.groq_vision_model.clone(),
                stt_model: settings.groq_stt_model.clone(),
                timeout: settings.openai_timeout,
                alt_models: Vec::new(),
            });
        }
        if let Some(key) = &settings.gemini_api_key {
            backends.push(Backend {
                name: "gemini".to_string(),
                api_key: key.clone(),
                base_url: settings.gemini_base_url.clone(),
                model: settings.gemini_model.clone(),
                vision_model: String::new(),
                stt_model: String::new(),
                timeout: settings.openai_timeout,
                alt_models: Vec::new(),
            });
        }
        if let Some(key) = &settings.openai_api_key {
            backends.push(Backend {
                name: "openai".to_string(),
                api_key: key.clone(),
                base_url: settings.openai_base_url.clone(),
                model: settings.openai_model.clone(),
                vision_model: String::new(),
                stt_model: "whisper-1".to_string(),
                timeout: settings.openai_timeout,
                alt_models: Vec::new(),
            });
        }

        // Reorder according to llm_order
        let order = &settings.llm_order;
        backends.sort_by(|a, b| {
            let pa = order.iter().position(|n| n == &a.name).unwrap_or(usize::MAX);
            let pb = order.iter().position(|n| n == &b.name).unwrap_or(usize::MAX);
            pa.cmp(&pb)
        });

        Self {
            backends,
            client: Client::new(),
        }
    }

    pub fn configured(&self) -> bool {
        !self.backends.is_empty()
    }

    pub fn backend_names(&self) -> Vec<String> {
        self.backends.iter().map(|b| b.name.clone()).collect()
    }

    pub async fn rewrite(
        &self,
        text: &str,
        style: &str,
        _target_lang: Option<&str>,
    ) -> Result<RewriteResult> {
        if !self.configured() {
            return Ok(self._offline_rewrite(text, style));
        }

        let user_prompt = format!(
            "Перепиши текст в стиле '{style}':\n{text}\nВерни строгий JSON без markdown."
        );

        let messages = vec![
            Message {
                role: "system",
                content: "Ты помощник по улучшению текста. Отвечай только валидным JSON.",
            },
            Message {
                role: "user",
                content: &user_prompt,
            },
        ];

        let mut last_err: Option<anyhow::Error> = None;

        for backend in &self.backends {
            match self._chat(backend, &messages, true).await {
                Ok(content) => {
                    let parsed = self._extract_json(&content);
                    let out = self._normalize(parsed, style);
                    return Ok(out);
                }
                Err(e) => {
                    tracing::warn!("LLM backend {} failed: {}", backend.name, e);
                    last_err = Some(e);
                }
            }
        }

        bail!("All LLM backends failed: {:?}", last_err);
    }

    async fn _chat(&self, backend: &Backend, messages: &[Message<'_>], want_json: bool) -> Result<String> {
        let url = format!("{}/chat/completions", backend.base_url.trim_end_matches('/'));

        let req = ChatRequest {
            model: &backend.model,
            temperature: 0.7,
            messages: messages.to_vec(),
            response_format: if want_json {
                Some(ResponseFormat { r#type: "json_object" })
            } else {
                None
            },
        };

        let resp = self
            .client
            .post(&url)
            .bearer_auth(&backend.api_key)
            .json(&req)
            .timeout(std::time::Duration::from_secs(backend.timeout))
            .send()
            .await
            .with_context(|| format!("POST {}", url))?;

        let status = resp.status();
        if !status.is_success() {
            let text = resp.text().await.unwrap_or_default();
            bail!("backend {} returned {}: {}", backend.name, status, text);
        }

        let parsed: ChatResponse = resp.json().await.with_context(|| "parse chat response")?;
        let content = parsed
            .choices
            .into_iter()
            .next()
            .map(|c| c.message.content)
            .unwrap_or_default();

        Ok(content)
    }

    fn _extract_json(&self, text: &str) -> serde_json::Value {
        let text = text.trim();
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(text) {
            return v;
        }
        if let Some(cap) = text
            .find("```json")
            .and_then(|s| text[s..].find("```"))
            .and_then(|end| {
                let start = text.find("```json").map(|i| i + 7)?;
                Some(&text[start..start + end])
            })
        {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(cap) {
                return v;
            }
        }
        serde_json::json!({"rewritten_text": text})
    }

    fn _normalize(&self, parsed: serde_json::Value, style: &str) -> RewriteResult {
        RewriteResult {
            intent: parsed
                .get("intent")
                .and_then(|v| v.as_str())
                .unwrap_or("other")
                .to_string(),
            language: parsed
                .get("language")
                .and_then(|v| v.as_str())
                .unwrap_or("ru")
                .to_string(),
            tone: parsed
                .get("tone")
                .and_then(|v| v.as_str())
                .unwrap_or(style)
                .to_string(),
            meaning: parsed
                .get("meaning")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            rewritten_text: parsed
                .get("rewritten_text")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            alternatives: parsed
                .get("alternatives")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|a| {
                            let style = a.get("style").and_then(|v| v.as_str()).unwrap_or("neutral").to_string();
                            let text = a.get("text").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            if text.is_empty() { None } else { Some(Alternative { style, text }) }
                        })
                        .collect()
                })
                .unwrap_or_default(),
            suggestion: parsed
                .get("suggestion")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            _backend: None,
        }
    }

    fn _offline_rewrite(&self, text: &str, style: &str) -> RewriteResult {
        let t = text.trim();
        let main = match style {
            "short" => {
                let first = t.split('.').next().unwrap_or(t);
                if first.is_empty() { t.to_string() } else { first.trim().to_string() + "." }
            }
            "formal" => format!("Здравствуйте! {} Заранее благодарю за понимание.", t),
            "soft" => format!("{} Надеюсь, это не причинит неудобств.", t),
            "confident" => t.to_string(),
            _ => t.to_string(),
        };
        RewriteResult {
            intent: "other".to_string(),
            language: "ru".to_string(),
            tone: style.to_string(),
            meaning: t.chars().take(200).collect(),
            rewritten_text: main,
            alternatives: Vec::new(),
            suggestion: String::new(),
            _backend: Some("offline".to_string()),
        }
    }

    pub async fn transcribe_voice(&self, _audio_bytes: &[u8]) -> Result<String> {
        bail!("STT not implemented yet");
    }

    pub async fn extract_text_from_image(&self, _image_bytes: &[u8]) -> Result<String> {
        bail!("Vision not implemented yet");
    }
}
