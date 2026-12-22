use sqlx::{FromRow, Result, SqliteExecutor, SqlitePool};

#[derive(Debug, FromRow)]
pub struct SecretRow {
    pub app_id: i64,
    pub kind: String,
    pub value: String,
    pub last4: String,
    pub updated_at: String,
}

pub async fn all(db: &SqlitePool) -> Result<Vec<SecretRow>> {
    sqlx::query_as("SELECT app_id, kind, value, last4, updated_at FROM secrets")
        .fetch_all(db)
        .await
}

pub async fn set(
    db: impl SqliteExecutor<'_>,
    app_id: i64,
    kind: &str,
    value: &str,
    last4: &str,
    updated_at: &str,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO secrets (app_id, kind, value, last4, updated_at) VALUES (?, ?, ?, ?, ?)
         ON CONFLICT (app_id, kind) DO UPDATE SET
             value = excluded.value, last4 = excluded.last4, updated_at = excluded.updated_at",
    )
    .bind(app_id)
    .bind(kind)
    .bind(value)
    .bind(last4)
    .bind(updated_at)
    .execute(db)
    .await?;
    Ok(())
}
