use teloxide::prelude::*;

pub async fn privacy(bot: Bot, chat_id: ChatId) -> ResponseResult<()> {
    bot.send_message(chat_id, "Конфиденциальность включена").await?;
    Ok(())
}

pub async fn no_privacy(bot: Bot, chat_id: ChatId) -> ResponseResult<()> {
    bot.send_message(chat_id, "Конфиденциальность отключена").await?;
    Ok(())
}

pub async fn yes_privacy(bot: Bot, chat_id: ChatId) -> ResponseResult<()> {
    bot.send_message(chat_id, "Согласие на обработку данных получено").await?;
    Ok(())
}

pub async fn report(bot: Bot, chat_id: ChatId, text: String) -> ResponseResult<()> {
    bot.send_message(chat_id, format!("Отправлено в поддержку: {}", text)).await?;
    Ok(())
}
