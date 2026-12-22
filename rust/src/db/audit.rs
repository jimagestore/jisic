use sqlx::{Result, SqliteExecutor};

/// `actor` is the IP of the user, or `system`.
pub async fn log(
    db: impl SqliteExecutor<'_>,
    actor: &str,
    action: &str,
    app_id: Option<i64>,
    detail: &str,
) -> Result<()> {
    sqlx::query("INSERT INTO audit_log (at, actor, action, app_id, detail) VALUES (?, ?, ?, ?, ?)")
        .bind(super::now())
        .bind(actor)
        .bind(action)
        .bind(app_id)
        .bind(detail)
        .execute(db)
        .await?;
    Ok(())
}
