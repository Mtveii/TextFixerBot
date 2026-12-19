use teloxide::prelude::*;
use crate::AppState;
use std::sync::Arc;

pub async fn decline(bot: Bot, chat_id: ChatId) -> ResponseResult<()> {
    bot.send_message(chat_id, "Напиши текст для отказа, и я перепишу его вежливо.").await?;
    Ok(())
}

pub async fn congrats(bot: Bot, chat_id: ChatId) -> ResponseResult<()> {
    bot.send_message(chat_id, "Напиши текст для поздравления.").await?;
    Ok(())
}

pub async fn apology(bot: Bot, chat_id: ChatId) -> ResponseResult<()> {
    bot.send_message(chat_id, "Напиши текст для извинений.").await?;
    Ok(())
}

pub async fn ask(bot: Bot, chat_id: ChatId) -> ResponseResult<()> {
    bot.send_message(chat_id, "Напиши вопрос, который нужно сформулировать.").await?;
    Ok(())
}

pub async fn handle_scenario_text(
    bot: Bot,
    msg: teloxide::types::Message,
    state: Arc<AppState>,
    scenario: &str,
) -> ResponseResult<()> {
    let text = msg.text().unwrap_or("");
    let chat_id = msg.chat.id;
    let result = state.provider.rewrite(text, scenario, None).await;
    match result {
        Ok(r) => {
            bot.send_message(chat_id, format!("{}\n\n{}", scenario, r.rewritten_text)).await?;
        }
        Err(e) => {
            tracing::warn!("scenario llm error: {}", e);
            bot.send_message(chat_id, "Ошибка генерации").await?;
        }
    }
    Ok(())
}
