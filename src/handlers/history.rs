use crate::db::DbPool;
use teloxide::prelude::*;

pub async fn history(bot: Bot, chat_id: ChatId, pool: DbPool) -> ResponseResult<()> {
    let rows: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT original_text, rewritten_text, style FROM results ORDER BY created_at DESC LIMIT 10",
    )
    .fetch_all(&pool)
    .await
    .unwrap_or_default();

    if rows.is_empty() {
        bot.send_message(chat_id, "История пуста").await?;
        return Ok(());
    }

    let mut text = "Последние результаты:\n\n".to_string();
    for (orig, rewritten, style) in rows {
        text.push_str(&format!("Стиль: {}\nОригинал: {}\nРезультат: {}\n\n", style, orig, rewritten));
    }

    bot.send_message(chat_id, text).await?;
    Ok(())
}

pub async fn forget_cmd(bot: Bot, chat_id: ChatId, pool: DbPool, user_id: i64) -> ResponseResult<()> {
    let _ = sqlx::query("DELETE FROM results WHERE user_id = $1")
        .bind(user_id)
        .execute(&pool)
        .await;
    bot.send_message(chat_id, "История очищена").await?;
    Ok(())
}
