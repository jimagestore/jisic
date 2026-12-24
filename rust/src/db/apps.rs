use sqlx::{FromRow, Result, SqliteExecutor, SqlitePool};

#[derive(Debug, FromRow)]
pub struct AppRow {
    pub id: i64,
    pub code: String,
    pub status: String,
    pub config_json: String,
    pub saved_at: String,
}

/// Every app with its config.
pub async fn all(db: &SqlitePool) -> Result<Vec<AppRow>> {
    sqlx::query_as(
        "SELECT a.id, a.code, a.status, c.config_json, c.saved_at
         FROM apps a JOIN app_configs c ON c.app_id = a.id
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

/// Replaces the config of the app and returns when it was saved.
pub async fn save_config(
    db: impl SqliteExecutor<'_>,
    app_id: i64,
    config_json: &str,
    actor: &str,
) -> Result<String> {
    let now = super::now();
    sqlx::query(
        "INSERT INTO app_configs (app_id, config_json, saved_at, saved_by) VALUES (?, ?, ?, ?)
         ON CONFLICT (app_id) DO UPDATE SET config_json = excluded.config_json,
             saved_at = excluded.saved_at, saved_by = excluded.saved_by",
    )
    .bind(app_id)
    .bind(config_json)
    .bind(&now)
    .bind(actor)
    .execute(db)
    .await?;
    Ok(now)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn saving_replaces_the_config() {
        let db = crate::db::open_memory().await;
        let id = insert(&db, "a", "test").await.unwrap();
        save_config(&db, id, "{\"n\":1}", "test").await.unwrap();
        let saved_at = save_config(&db, id, "{\"n\":2}", "test").await.unwrap();
        let rows = all(&db).await.unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!((&*rows[0].config_json, &rows[0].saved_at), ("{\"n\":2}", &saved_at));
    }
}
