use crate::db::DbPool;
use anyhow::Result;

pub async fn check_and_bump(
    pool: &DbPool,
    user_id: i64,
    kind: &str,
    free_limit: i32,
    premium_limit: i32,
    is_premium: bool,
) -> Result<(bool, i32, i32)> {
    let limit = if is_premium { premium_limit } else { free_limit };

    let col = match kind {
        "voice" => "count_voice",
        "vision" => "count_vision",
        _ => "count_text",
    };

    // Ensure usage row exists
    sqlx::query(
        r#"
        INSERT INTO usage (user_id, count_text, count_voice, count_vision)
        VALUES ($1, 0, 0, 0)
        ON CONFLICT (user_id) DO NOTHING
        "#,
    )
    .bind(user_id)
    .execute(pool)
    .await?;

    // Atomic increment if under limit
    let res = sqlx::query(
        &format!(
            r#"
            UPDATE usage
            SET {col} = {col} + 1
            WHERE user_id = $1
              AND (count_text + count_voice + count_vision) < $2
            "#,
        )
    )
    .bind(user_id)
    .bind(limit as i64)
    .execute(pool)
    .await?;

    let allowed = res.rows_affected() > 0;

    // Re-read used count
    let row: Option<(i32, i32, i32)> = sqlx::query_as(
        "SELECT count_text, count_voice, count_vision FROM usage WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await?;

    let (ct, cv, cvi) = row.unwrap_or((0, 0, 0));
    let used = ct + cv + cvi;

    Ok((allowed, used, limit))
}
