use serde::Serialize;
use sqlx::{FromRow, Result, SqliteConnection, SqliteExecutor, SqlitePool};

#[derive(Debug, FromRow)]
pub struct AppRow {
    pub id: i64,
    pub code: String,
    pub status: String,
    pub version: i64,
    pub config_json: String,
}

#[derive(Debug, FromRow, Serialize)]
pub struct VersionRow {
    pub version: i64,
    pub active: bool,
    pub created_at: String,
    pub created_by: String,
}

/// Every app with its active config.
pub async fn all(db: &SqlitePool) -> Result<Vec<AppRow>> {
    sqlx::query_as(
        "SELECT a.id, a.code, a.status, c.version, c.config_json
         FROM apps a JOIN app_configs c ON c.app_id = a.id AND c.active = 1
         ORDER BY a.id",
    )
    .fetch_all(db)
    .await
}

pub async fn insert(db: impl SqliteExecutor<'_>, code: &str, actor: &str) -> Result<i64> {
    sqlx::query_scalar(
        "INSERT INTO apps (code, status, created_at, created_by)
         VALUES (?, 'active', ?, ?) RETURNING id",
    )
    .bind(code)
    .bind(super::now())
    .bind(actor)
    .fetch_one(db)
    .await
}

pub async fn set_status(db: impl SqliteExecutor<'_>, app_id: i64, status: &str) -> Result<()> {
    sqlx::query("UPDATE apps SET status = ? WHERE id = ?")
        .bind(status)
        .bind(app_id)
        .execute(db)
        .await?;
    Ok(())
}

/// Removes the app and, by cascade, all of its data except `audit_log`.
pub async fn delete(db: impl SqliteExecutor<'_>, app_id: i64) -> Result<()> {
    sqlx::query("DELETE FROM apps WHERE id = ?")
        .bind(app_id)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn versions(db: &SqlitePool, app_id: i64) -> Result<Vec<VersionRow>> {
    sqlx::query_as(
        "SELECT version, active, created_at, created_by
         FROM app_configs WHERE app_id = ? ORDER BY version DESC",
    )
    .bind(app_id)
    .fetch_all(db)
    .await
}

pub async fn config_of(db: &SqlitePool, app_id: i64, version: i64) -> Result<Option<String>> {
    sqlx::query_scalar("SELECT config_json FROM app_configs WHERE app_id = ? AND version = ?")
        .bind(app_id)
        .bind(version)
        .fetch_optional(db)
        .await
}

/// Writes a new active version and returns its number.
pub async fn add_version(
    tx: &mut SqliteConnection,
    app_id: i64,
    config_json: &str,
    actor: &str,
) -> Result<i64> {
    sqlx::query("UPDATE app_configs SET active = 0 WHERE app_id = ?")
        .bind(app_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query_scalar(
        "INSERT INTO app_configs (app_id, version, config_json, active, created_at, created_by)
         VALUES (?1, (SELECT COALESCE(MAX(version), 0) + 1 FROM app_configs WHERE app_id = ?1),
                 ?2, 1, ?3, ?4)
         RETURNING version",
    )
    .bind(app_id)
    .bind(config_json)
    .bind(super::now())
    .bind(actor)
    .fetch_one(tx)
    .await
}

pub async fn activate_version(tx: &mut SqliteConnection, app_id: i64, version: i64) -> Result<()> {
    sqlx::query("UPDATE app_configs SET active = 0 WHERE app_id = ?")
        .bind(app_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE app_configs SET active = 1 WHERE app_id = ? AND version = ?")
        .bind(app_id)
        .bind(version)
        .execute(tx)
        .await?;
    Ok(())
}
