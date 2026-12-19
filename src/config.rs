use std::collections::HashSet;

#[derive(Debug, Clone)]
pub struct Settings {
    pub bot_token: String,
    pub admin_ids: HashSet<i64>,
    pub openai_api_key: Option<String>,
    pub openai_base_url: String,
    pub openai_model: String,
    pub groq_api_key: Option<String>,
    pub groq_base_url: String,
    pub groq_model: String,
    pub groq_vision_model: String,
    pub groq_stt_model: String,
    pub gemini_api_key: Option<String>,
    pub gemini_base_url: String,
    pub gemini_model: String,
    pub openai_timeout: u64,
    pub llm_order: Vec<String>,
    pub database_url: String,
    pub postgres_url: Option<String>,
    pub redis_url: Option<String>,
    pub webhook_url: Option<String>,
    pub webhook_path: String,
    pub webhook_secret: Option<String>,
    pub webhook_port: u16,
    pub free_daily_limit: i32,
    pub premium_daily_limit: i32,
    pub premium_stars_price: i32,
    pub default_language: String,
    pub log_level: String,
}

impl Settings {
    pub fn from_env() -> anyhow::Result<Self> {
        dotenvy::dotenv().ok();

        let admin_ids: HashSet<i64> = std::env::var("ADMIN_IDS")
            .unwrap_or_default()
            .split([';', ','])
            .filter_map(|p| {
                let p = p.trim();
                if p.is_empty() { None } else { p.parse().ok() }
            })
            .collect();

        let llm_order: Vec<String> = std::env::var("LLM_ORDER")
            .unwrap_or_else(|_| "groq,gemini,openai".to_string())
            .split(',')
            .map(|s| s.trim().to_lowercase())
            .filter(|s| !s.is_empty())
            .collect();

        Ok(Self {
            bot_token: std::env::var("BOT_TOKEN")?,
            admin_ids,
            openai_api_key: std::env::var("OPENAI_API_KEY").ok(),
            openai_base_url: std::env::var("OPENAI_BASE_URL").unwrap_or_else(|_| "https://api.openai.com/v1".to_string()),
            openai_model: std::env::var("OPENAI_MODEL").unwrap_or_else(|_| "gpt-4o-mini".to_string()),
            groq_api_key: std::env::var("GROQ_API_KEY").ok(),
            groq_base_url: std::env::var("GROQ_BASE_URL").unwrap_or_else(|_| "https://api.groq.com/openai/v1".to_string()),
            groq_model: std::env::var("GROQ_MODEL").unwrap_or_else(|_| "openai/gpt-oss-20b".to_string()),
            groq_vision_model: std::env::var("GROQ_VISION_MODEL").unwrap_or_else(|_| "qwen/qwen3.8-27b".to_string()),
            groq_stt_model: std::env::var("GROQ_STT_MODEL").unwrap_or_else(|_| "whisper-large-v3-turbo".to_string()),
            gemini_api_key: std::env::var("GEMINI_API_KEY").ok(),
            gemini_base_url: std::env::var("GEMINI_BASE_URL").unwrap_or_else(|_| "https://generativelanguage.googleapis.com/v1beta/openai/".to_string()),
            gemini_model: std::env::var("GEMINI_MODEL").unwrap_or_else(|_| "gemini-3.6-flash".to_string()),
            openai_timeout: std::env::var("OPENAI_TIMEOUT").unwrap_or_else(|_| "60".to_string()).parse()?,
            llm_order,
            database_url: std::env::var("DATABASE_URL").unwrap_or_else(|_| "sqlite+aiosqlite:///./data.db".to_string()),
            postgres_url: std::env::var("POSTGRES_URL").ok(),
            redis_url: std::env::var("REDIS_URL").ok(),
            webhook_url: std::env::var("WEBHOOK_URL").ok(),
            webhook_path: std::env::var("WEBHOOK_PATH").unwrap_or_else(|_| "/webhook".to_string()),
            webhook_secret: std::env::var("WEBHOOK_SECRET").ok(),
            webhook_port: std::env::var("WEBHOOK_PORT").unwrap_or_else(|_| "8080".to_string()).parse()?,
            free_daily_limit: std::env::var("FREE_DAILY_LIMIT").unwrap_or_else(|_| "20".to_string()).parse()?,
            premium_daily_limit: std::env::var("PREMIUM_DAILY_LIMIT").unwrap_or_else(|_| "500".to_string()).parse()?,
            premium_stars_price: std::env::var("PREMIUM_STARS_PRICE").unwrap_or_else(|_| "150".to_string()).parse()?,
            default_language: std::env::var("DEFAULT_LANGUAGE").unwrap_or_else(|_| "ru".to_string()),
            log_level: std::env::var("LOG_LEVEL").unwrap_or_else(|_| "INFO".to_string()),
        })
    }

    pub fn effective_database_url(&self) -> String {
        if self.database_url.starts_with("postgres") {
            return self.database_url.clone();
        }
        if let Some(pg) = &self.postgres_url {
            return pg.clone();
        }
        self.database_url.clone()
    }

    pub fn llm_configured(&self) -> bool {
        self.openai_api_key.is_some() || self.groq_api_key.is_some() || self.gemini_api_key.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_defaults() {
        let s = Settings {
            bot_token: "test".to_string(),
            admin_ids: Default::default(),
            openai_api_key: None,
            openai_base_url: "https://api.openai.com/v1".to_string(),
            openai_model: "gpt-4o-mini".to_string(),
            groq_api_key: None,
            groq_base_url: "https://api.groq.com/openai/v1".to_string(),
            groq_model: "openai/gpt-oss-20b".to_string(),
            groq_vision_model: "qwen/qwen3.8-27b".to_string(),
            groq_stt_model: "whisper-large-v3-turbo".to_string(),
            gemini_api_key: None,
            gemini_base_url: "https://generativelanguage.googleapis.com/v1beta/openai/".to_string(),
            gemini_model: "gemini-3.6-flash".to_string(),
            openai_timeout: 60,
            llm_order: vec!["groq".to_string(), "gemini".to_string(), "openai".to_string()],
            database_url: "sqlite+aiosqlite:///./data.db".to_string(),
            postgres_url: None,
            redis_url: None,
            webhook_url: None,
            webhook_path: "/webhook".to_string(),
            webhook_secret: None,
            webhook_port: 8080,
            free_daily_limit: 20,
            premium_daily_limit: 500,
            premium_stars_price: 150,
            default_language: "ru".to_string(),
            log_level: "INFO".to_string(),
        };
        assert_eq!(s.free_daily_limit, 20);
        assert_eq!(s.premium_daily_limit, 500);
        assert!(!s.llm_configured());
    }
}
