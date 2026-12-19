use crate::db::DbPool;
use teloxide::prelude::*;

pub async fn favorites(bot: Bot, chat_id: ChatId, pool: DbPool, user_id: i64) -> ResponseResult<()> {
    let rows: Vec<(String,)> = sqlx::query_as("SELECT text FROM favorites WHERE user_id = $1 ORDER BY created_at DESC LIMIT 10")
        .bind(user_id)
        .fetch_all(&pool)
        .await
        .unwrap_or_default();

    if rows.is_empty() {
        bot.send_message(chat_id, "Избранное пусто").await?;
        return Ok(());
    }

    let mut text = "Избранное:\n\n".to_string();
    for (t,) in rows {
        text.push_str(&format!("• {}\n", t));
    }

    bot.send_message(chat_id, text).await?;
    Ok(())
}

pub async fn add_favorite(pool: DbPool, user_id: i64, text: &str) -> anyhow::Result<()> {
    sqlx::query("INSERT INTO favorites (user_id, text) VALUES ($1, $2)")
        .bind(user_id)
        .bind(text)
        .execute(&pool)
        .await?;
    Ok(())
}
