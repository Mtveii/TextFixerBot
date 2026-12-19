use teloxide::prelude::*;
use teloxide::types::{InlineQueryResultArticle, InputMessageContent, InputMessageContentText};
use crate::AppState;
use std::sync::Arc;

pub async fn inline_query(
    bot: Bot,
    q: teloxide::types::InlineQuery,
    state: Arc<AppState>,
) -> ResponseResult<()> {
    let query = q.query;
    if query.is_empty() {
        return Ok(());
    }

    let result = state.provider.rewrite(&query, "neutral", None).await;
    let rewritten = match result {
        Ok(r) => r.rewritten_text,
        Err(_) => query.clone(),
    };

    let article = InlineQueryResultArticle::new(
        format!("{}", q.id),
        "Переписать",
        InputMessageContent::Text(InputMessageContentText::new(rewritten)),
    );

    bot.answer_inline_query(q.id, vec![article.into()]).await?;
    Ok(())
}
