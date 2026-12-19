use std::collections::HashMap;
use std::sync::Arc;
use teloxide::prelude::*;
use teloxide::types::{Message, Update};
use tokio::sync::Mutex;
use tracing::{info, warn};

mod ai;
mod config;
mod db;
mod handlers;
mod rate_limit;
mod state;

use ai::LLMProvider;
use config::Settings;
use db::DbPool;
use handlers::{
    admin, favorites, history, inline, premium, privacy, scenarios, start, user_settings,
};
use state::{PendingStore, PendingValue};

struct AppState {
    settings: Settings,
    pool: DbPool,
    pending: PendingStore,
    provider: LLMProvider,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt::init();

    let settings = Settings::from_env()?;
    info!("settings loaded");

    let pool = db::init_pool(&settings.effective_database_url()).await?;
    db::ensure_schema(&pool).await?;
    info!("database pool initialized");

    let pending: PendingStore = Arc::new(Mutex::new(HashMap::new()));
    info!("pending store ready");

    let provider = LLMProvider::from_settings(&settings);
    info!(
        "llm provider ready (backends={:?})",
        provider.backend_names()
    );

    let state = Arc::new(AppState {
        settings,
        pool,
        pending,
        provider,
    });

    let bot = Bot::new(&state.settings.bot_token);

    let handler = dptree::entry()
        .branch(Update::filter_message().endpoint(|bot, msg, state: Arc<AppState>| async move {
            if let Err(e) = handle_message(bot, msg, state).await {
                warn!("message handler error: {}", e);
            }
            Ok::<(), teloxide::RequestError>(())
        }))
        .branch(
            Update::filter_inline_query()
                .endpoint(|bot, q, state: Arc<AppState>| async move {
                    if let Err(e) = inline::inline_query(bot, q, state).await {
                        warn!("inline handler error: {}", e);
                    }
                    Ok::<(), teloxide::RequestError>(())
                }),
        );

    Dispatcher::builder(bot, handler)
        .dependencies(dptree::deps![state.clone()])
        .build()
        .dispatch()
        .await;

    Ok(())
}

async fn handle_message(bot: Bot, msg: Message, state: Arc<AppState>) -> anyhow::Result<()> {
    let chat_id = msg.chat.id;
    let from = msg.from.as_ref();
    let user_id = from.map(|u| u.id.0).unwrap_or(0) as i64;

    // Ensure user exists
    ensure_user(&state.pool, user_id).await?;

    // Check banned
    if is_banned(&state.pool, user_id).await? {
        bot.send_message(chat_id, "Вы забанены").await?;
        return Ok(());
    }

    if let Some(text) = msg.text() {
        if let Some(cmd) = text.strip_prefix('/') {
            return handle_command(bot, chat_id, cmd, state, user_id).await;
        }
        return handle_text(bot, msg, state, user_id).await;
    }

    if let Some(voice) = msg.voice() {
        return handle_voice(bot, chat_id, state, user_id, voice.file.id.clone()).await;
    }

    if let Some(photos) = msg.photo() {
        let file_id = photos
            .iter()
            .last()
            .map(|p| p.file.id.clone())
            .unwrap_or_default();
        return handle_photo(bot, chat_id, state, user_id, file_id).await;
    }

    bot.send_message(chat_id, "Поддерживаются только текст, голосовые и фото").await?;
    Ok(())
}

async fn ensure_user(pool: &DbPool, user_id: i64) -> anyhow::Result<()> {
    sqlx::query(
        r#"
        INSERT INTO users (id, is_premium, is_banned)
        VALUES ($1, FALSE, FALSE)
        ON CONFLICT (id) DO NOTHING
        "#,
    )
    .bind(user_id)
    .execute(pool)
    .await?;
    Ok(())
}

async fn is_banned(pool: &DbPool, user_id: i64) -> anyhow::Result<bool> {
    let row: Option<(bool,)> = sqlx::query_as("SELECT is_banned FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_optional(pool)
        .await?;
    Ok(row.map(|r| r.0).unwrap_or(false))
}

async fn handle_command(
    bot: Bot,
    chat_id: ChatId,
    cmd: &str,
    state: Arc<AppState>,
    user_id: i64,
) -> anyhow::Result<()> {
    let (cmd_name, rest) = match cmd.split_once(' ') {
        Some((n, r)) => (n, r.trim()),
        None => (cmd, ""),
    };

    let admin_ids = &state.settings.admin_ids;

    match cmd_name {
        "start" => start::start(bot, chat_id).await?,
        "help" => start::help(bot, chat_id).await?,
        "cancel" => {
            start::cancel(bot, chat_id, state.clone(), user_id as u64).await?;
        }
        "forget" => {
            history::forget_cmd(bot, chat_id, state.pool.clone(), user_id).await?;
        }
        "history" => {
            history::history(bot, chat_id, state.pool.clone()).await?;
        }
        "favorites" => {
            favorites::favorites(bot, chat_id, state.pool.clone(), user_id).await?;
        }
        "premium" => {
            premium::premium(bot, chat_id, state.settings.premium_stars_price as u32).await?;
        }
        "admin" => {
            admin::admin(bot, chat_id).await?;
        }
        "grantprem" => {
            premium::grant_prem(bot, chat_id, &state.pool, rest.parse().unwrap_or(0)).await?;
        }
        "revokeprem" => {
            premium::revoke_prem(bot, chat_id, &state.pool, rest.parse().unwrap_or(0)).await?;
        }
        "ban" => {
            admin::ban(
                bot,
                chat_id,
                state.pool.clone(),
                admin_ids,
                rest.parse().unwrap_or(0),
                user_id,
            )
            .await?;
        }
        "unban" => {
            admin::unban(
                bot,
                chat_id,
                state.pool.clone(),
                admin_ids,
                rest.parse().unwrap_or(0),
                user_id,
            )
            .await?;
        }
        "users" => {
            admin::users_list(bot, chat_id, state.pool.clone(), rest).await?;
        }
        "user" => {
            admin::user_card(bot, chat_id, state.pool.clone(), rest.parse().unwrap_or(0)).await?;
        }
        "report" => {
            privacy::report(bot, chat_id, rest.to_string()).await?;
        }
        "mystyle" => {
            user_settings::my_style(bot, chat_id).await?;
        }
        "setstyle" => {
            user_settings::set_style(bot, chat_id, rest.to_string()).await?;
        }
        "to" => {
            user_settings::to_recipient(bot, chat_id, rest.to_string()).await?;
        }
        "situations" => {
            user_settings::situations(bot, chat_id).await?;
        }
        "decline" => {
            scenarios::decline(bot, chat_id).await?;
        }
        "congrats" => {
            scenarios::congrats(bot, chat_id).await?;
        }
        "apology" => {
            scenarios::apology(bot, chat_id).await?;
        }
        "ask" => {
            scenarios::ask(bot, chat_id).await?;
        }
        "privacy" => {
            privacy::privacy(bot, chat_id).await?;
        }
        "noprivacy" => {
            privacy::no_privacy(bot, chat_id).await?;
        }
        "yesprivacy" => {
            privacy::yes_privacy(bot, chat_id).await?;
        }
        _ => {
            bot.send_message(chat_id, "Неизвестная команда. Напиши /help").await?;
        }
    }

    Ok(())
}

async fn handle_text(
    bot: Bot,
    msg: Message,
    state: Arc<AppState>,
    user_id: i64,
) -> anyhow::Result<()> {
    let chat_id = msg.chat.id;
    let text = msg.text().unwrap().to_string();

    // Rate limit
    let row: Option<(bool,)> = sqlx::query_as("SELECT is_premium FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_optional(&state.pool)
        .await?;
    let is_premium = row.map(|r| r.0).unwrap_or(false);

    let (allowed, used, limit) = rate_limit::check_and_bump(
        &state.pool,
        user_id,
        "text",
        state.settings.free_daily_limit,
        state.settings.premium_daily_limit,
        is_premium,
    )
    .await
    .unwrap_or((false, 0, state.settings.free_daily_limit));

    if !allowed {
        bot.send_message(
            chat_id,
            format!(
                "Лимит исчерпан ({}/{}). Оформи Premium, чтобы продолжить.",
                used, limit
            ),
        )
        .await?;
        return Ok(());
    }

    // Store pending
    state
        .pending
        .lock()
        .await
        .insert(user_id as u64, PendingValue::new(text.clone()));

    // Rewrite via LLM
    match state.provider.rewrite(&text, "neutral", None).await {
        Ok(result) => {
            // Save result to history
            let _ = sqlx::query(
                "INSERT INTO results (user_id, original_text, rewritten_text, style) VALUES ($1, $2, $3, $4)",
            )
            .bind(user_id)
            .bind(text)
            .bind(&result.rewritten_text)
            .bind(&result.tone)
            .execute(&state.pool)
            .await;

            bot.send_message(
                chat_id,
                format!("Вариант:\n{}", result.rewritten_text),
            )
            .await?;
        }
        Err(e) => {
            warn!("llm error: {}", e);
            bot.send_message(chat_id, "Ошибка генерации, попробуйте позже").await?;
        }
    }

    Ok(())
}

async fn handle_voice(
    bot: Bot,
    chat_id: ChatId,
    state: Arc<AppState>,
    user_id: i64,
    file_id: teloxide::types::FileId,
) -> anyhow::Result<()> {

    // Download file
    let file = bot.get_file(file_id).await?;
    let file_path = file.path;
    let file_url = format!(
        "https://api.telegram.org/file/bot{}/{}",
        state.settings.bot_token, file_path
    );

    let bytes = reqwest::get(file_url).await?.bytes().await?.to_vec();

    // Transcribe
    let text = match state.provider.transcribe_voice(&bytes).await {
        Ok(t) => t,
        Err(e) => {
            warn!("stt error: {}", e);
            bot.send_message(chat_id, "Не удалось распознать голосовое").await?;
            return Ok(());
        }
    };

    if text.trim().is_empty() {
        bot.send_message(chat_id, "Голосовое пустое").await?;
        return Ok(());
    }

    // Rate limit
    let row: Option<(bool,)> = sqlx::query_as("SELECT is_premium FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_optional(&state.pool)
        .await?;
    let is_premium = row.map(|r| r.0).unwrap_or(false);

    let (allowed, used, limit) = rate_limit::check_and_bump(
        &state.pool,
        user_id,
        "voice",
        state.settings.free_daily_limit,
        state.settings.premium_daily_limit,
        is_premium,
    )
    .await
    .unwrap_or((false, 0, state.settings.free_daily_limit));

    if !allowed {
        bot.send_message(
            chat_id,
            format!("Лимит голосовых исчерпан ({}/{})", used, limit),
        )
        .await?;
        return Ok(());
    }

    // Rewrite
    match state.provider.rewrite(&text, "neutral", None).await {
        Ok(result) => {
            bot.send_message(
                chat_id,
                format!("Расшифровка: {}\n\nВариант:\n{}", text, result.rewritten_text),
            )
            .await?;
        }
        Err(e) => {
            warn!("llm error: {}", e);
            bot.send_message(chat_id, "Ошибка генерации").await?;
        }
    }

    Ok(())
}

async fn handle_photo(
    bot: Bot,
    chat_id: ChatId,
    state: Arc<AppState>,
    user_id: i64,
    file_id: teloxide::types::FileId,
) -> anyhow::Result<()> {

    let file = bot.get_file(file_id).await?;
    let file_path = file.path;
    let file_url = format!(
        "https://api.telegram.org/file/bot{}/{}",
        state.settings.bot_token, file_path
    );

    let bytes = reqwest::get(file_url).await?.bytes().await?.to_vec();

    let text = match state.provider.extract_text_from_image(&bytes).await {
        Ok(t) => t,
        Err(e) => {
            warn!("vision error: {}", e);
            bot.send_message(chat_id, "Не удалось распознать текст на фото").await?;
            return Ok(());
        }
    };

    if text.trim().is_empty() {
        bot.send_message(chat_id, "Текст на фото не найден").await?;
        return Ok(());
    }

    // Rate limit
    let row: Option<(bool,)> = sqlx::query_as("SELECT is_premium FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_optional(&state.pool)
        .await?;
    let is_premium = row.map(|r| r.0).unwrap_or(false);

    let (allowed, used, limit) = rate_limit::check_and_bump(
        &state.pool,
        user_id,
        "vision",
        state.settings.free_daily_limit,
        state.settings.premium_daily_limit,
        is_premium,
    )
    .await
    .unwrap_or((false, 0, state.settings.free_daily_limit));

    if !allowed {
        bot.send_message(
            chat_id,
            format!("Лимит фото исчерпан ({}/{})", used, limit),
        )
        .await?;
        return Ok(());
    }

    match state.provider.rewrite(&text, "neutral", None).await {
        Ok(result) => {
            bot.send_message(
                chat_id,
                format!("Текст с фото: {}\n\nВариант:\n{}", text, result.rewritten_text),
            )
            .await?;
        }
        Err(e) => {
            warn!("llm error: {}", e);
            bot.send_message(chat_id, "Ошибка генерации").await?;
        }
    }

    Ok(())
}
