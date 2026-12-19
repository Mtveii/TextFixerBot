use crate::state::PendingValue;
use std::sync::Arc;
use teloxide::prelude::*;

use crate::AppState;

pub async fn start(bot: Bot, chat_id: ChatId) -> ResponseResult<()> {
    bot.send_message(chat_id, "Сделай нормально").await?;
    Ok(())
}

pub async fn help(bot: Bot, chat_id: ChatId) -> ResponseResult<()> {
    bot.send_message(
        chat_id,
        "/start — приветствие\n/cancel — выход\n/history — история\n/forget — очистить данные\n/premium — Premium\n/admin — админ-панель",
    )
    .await?;
    Ok(())
}

pub async fn cancel(
    bot: Bot,
    chat_id: ChatId,
    state: Arc<AppState>,
    user_id: u64,
) -> ResponseResult<()> {
    state.pending.lock().await.remove(&user_id);
    bot.send_message(chat_id, "Отменено").await?;
    Ok(())
}

pub async fn store_pending(state: Arc<AppState>, user_id: u64, text: String) {
    state
        .pending
        .lock()
        .await
        .insert(user_id, PendingValue::new(text));
}
