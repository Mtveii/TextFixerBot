use teloxide::prelude::*;

pub async fn my_style(bot: Bot, chat_id: ChatId) -> ResponseResult<()> {
    bot.send_message(chat_id, "Текущий стиль: нейтральный").await?;
    Ok(())
}

pub async fn set_style(bot: Bot, chat_id: ChatId, style: String) -> ResponseResult<()> {
    bot.send_message(chat_id, format!("Стиль установлен: {}", style)).await?;
    Ok(())
}

pub async fn to_recipient(bot: Bot, chat_id: ChatId, recipient: String) -> ResponseResult<()> {
    bot.send_message(chat_id, format!("Получатель: {}", recipient)).await?;
    Ok(())
}

pub async fn situations(bot: Bot, chat_id: ChatId) -> ResponseResult<()> {
    bot.send_message(chat_id, "Ситуации: деловая, личная, просьба, извинения, поздравление").await?;
    Ok(())
}
