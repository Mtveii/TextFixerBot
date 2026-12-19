use crate::db::DbPool;
use std::collections::HashSet;
use teloxide::prelude::*;

pub async fn admin(bot: Bot, chat_id: ChatId) -> ResponseResult<()> {
    bot.send_message(chat_id, "Админ-панель:\n/ban <id>\n/unban <id>\n/grantprem <id>\n/revokeprem <id>\n/users <all|premium|free|banned> [page]\n/user <id>").await?;
    Ok(())
}

pub async fn ban(
    bot: Bot,
    chat_id: ChatId,
    pool: DbPool,
    admin_ids: &HashSet<i64>,
    tg_id: i64,
    from_id: i64,
) -> ResponseResult<()> {
    if !admin_ids.contains(&from_id) {
        bot.send_message(chat_id, "Нет прав").await?;
        return Ok(());
    }
    if admin_ids.contains(&tg_id) {
        bot.send_message(chat_id, "Нельзя забанить админа").await?;
        return Ok(());
    }
    let _ = sqlx::query("UPDATE users SET is_banned = TRUE WHERE id = $1")
        .bind(tg_id)
        .execute(&pool)
        .await;
    bot.send_message(chat_id, format!("Забанен {}", tg_id)).await?;
    Ok(())
}

pub async fn unban(
    bot: Bot,
    chat_id: ChatId,
    pool: DbPool,
    admin_ids: &HashSet<i64>,
    tg_id: i64,
    from_id: i64,
) -> ResponseResult<()> {
    if !admin_ids.contains(&from_id) {
        bot.send_message(chat_id, "Нет прав").await?;
        return Ok(());
    }
    let _ = sqlx::query("UPDATE users SET is_banned = FALSE WHERE id = $1")
        .bind(tg_id)
        .execute(&pool)
        .await;
    bot.send_message(chat_id, format!("Разбанен {}", tg_id)).await?;
    Ok(())
}

pub async fn users_list(bot: Bot, chat_id: ChatId, pool: DbPool, filter: &str) -> ResponseResult<()> {
    let query = match filter {
        "premium" => "SELECT id FROM users WHERE is_premium = TRUE LIMIT 20",
        "free" => "SELECT id FROM users WHERE is_premium = FALSE LIMIT 20",
        "banned" => "SELECT id FROM users WHERE is_banned = TRUE LIMIT 20",
        _ => "SELECT id FROM users LIMIT 20",
    };
    let rows: Vec<(i64,)> = sqlx::query_as(query)
        .fetch_all(&pool)
        .await
        .unwrap_or_default();

    let mut text = format!("Пользователи ({}):\n", filter);
    for (id,) in rows {
        text.push_str(&format!("• {}\n", id));
    }

    bot.send_message(chat_id, text).await?;
    Ok(())
}

pub async fn user_card(bot: Bot, chat_id: ChatId, pool: DbPool, tg_id: i64) -> ResponseResult<()> {
    let row: Option<(bool, i32, i32, i32)> = sqlx::query_as(
        "SELECT is_premium, count_text, count_voice, count_vision FROM users LEFT JOIN usage ON users.id = usage.user_id WHERE users.id = $1",
    )
    .bind(tg_id)
    .fetch_optional(&pool)
    .await
    .unwrap_or(None);

    match row {
        Some((premium, ct, cv, cvi)) => {
            bot.send_message(
                chat_id,
                format!("Пользователь {}\nPremium: {}\nТекстов: {}\nГолосов: {}\nФото: {}", tg_id, premium, ct, cv, cvi),
            ).await?;
        }
        None => {
            bot.send_message(chat_id, "Пользователь не найден").await?;
        }
    }
    Ok(())
}
