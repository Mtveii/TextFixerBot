use teloxide::prelude::*;
use teloxide::types::LabeledPrice;

pub async fn premium(bot: Bot, chat_id: ChatId, price: u32) -> ResponseResult<()> {
    let title = "Premium";
    let description = "Премиум-подписка на месяц";
    let payload = "premium_monthly";
    let currency = "XTR";
    let prices = vec![LabeledPrice { label: "Premium".to_string(), amount: price }];

    bot.send_invoice(
        chat_id,
        title,
        description,
        payload,
        currency,
        prices,
    )
    .await?;

    Ok(())
}

pub async fn grant_prem(bot: Bot, chat_id: ChatId, pool: &crate::db::DbPool, tg_id: i64) -> ResponseResult<()> {
    let _ = sqlx::query("UPDATE users SET is_premium = TRUE WHERE id = $1")
        .bind(tg_id)
        .execute(pool)
        .await;
    bot.send_message(chat_id, format!("Premium выдан пользователю {}", tg_id)).await?;
    Ok(())
}

pub async fn revoke_prem(bot: Bot, chat_id: ChatId, pool: &crate::db::DbPool, tg_id: i64) -> ResponseResult<()> {
    let _ = sqlx::query("UPDATE users SET is_premium = FALSE WHERE id = $1")
        .bind(tg_id)
        .execute(pool)
        .await;
    bot.send_message(chat_id, format!("Premium отозван у {}", tg_id)).await?;
    Ok(())
}
