use sqlx::{FromRow, Result, SqliteExecutor};

#[derive(Debug, Clone, Default, FromRow)]
pub struct SyncState {
    /// Events are complete up to this time.
    pub head_at: Option<String>,
    /// Events are complete back to this time.
    pub tail_at: Option<String>,
    pub backfill_done: bool,
    pub updated_at: String,
}

pub async fn get(db: impl SqliteExecutor<'_>, app_id: i64) -> Result<SyncState> {
    Ok(sqlx::query_as(
        "SELECT head_at, tail_at, backfill_done, updated_at FROM sync_state WHERE app_id = ?",
    )
    .bind(app_id)
    .fetch_optional(db)
    .await?
    .unwrap_or_default())
}

pub async fn set(db: impl SqliteExecutor<'_>, app_id: i64, state: &SyncState) -> Result<()> {
    sqlx::query(
        "INSERT INTO sync_state (app_id, head_at, tail_at, backfill_done, updated_at)
         VALUES (?, ?, ?, ?, ?)
         ON CONFLICT (app_id) DO UPDATE SET
             head_at = excluded.head_at, tail_at = excluded.tail_at,
             backfill_done = excluded.backfill_done, updated_at = excluded.updated_at",
    )
    .bind(app_id)
    .bind(&state.head_at)
    .bind(&state.tail_at)
    .bind(state.backfill_done)
    .bind(super::now())
    .execute(db)
    .await?;
    Ok(())
}
