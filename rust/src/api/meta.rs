//! `GET /api/meta`: light status of every active app. Clients poll it.

use axum::Json;
use axum::extract::State;
use serde::Serialize;

use super::ApiError;
use crate::auth::ReportSession;
use crate::db;
use crate::state::AppState;
use crate::store;

#[derive(Serialize)]
pub struct Meta {
    apps: Vec<AppMeta>,
}

#[derive(Serialize)]
struct AppMeta {
    code: String,
    name: String,
    icon_url: String,
    data_version: u64,
    sync: SyncMeta,
    warning_counts: WarningCounts,
    sync_error: Option<String>,
}

#[derive(Serialize)]
struct SyncMeta {
    /// Events are complete up to here. Null until the first sync is done.
    events_at: Option<String>,
    shops_at: Option<String>,
    new_events: u64,
    /// Events are complete back to here, while history is loading.
    tail_at: Option<String>,
    backfill_done: bool,
    shops_done: u64,
    shops_total: u64,
}

#[derive(Serialize)]
pub struct WarningCounts {
    pub unmatched_charges: usize,
    pub multi_active_subs: usize,
    pub shops_not_found: usize,
    pub missing_keys: usize,
}

pub fn count_warnings(state: &AppState, app_id: i64, code: &str) -> WarningCounts {
    let warnings = store::get(state, code)
        .map(|d| d.warnings.clone())
        .unwrap_or_default();
    WarningCounts {
        unmatched_charges: warnings.unmatched_charges.len(),
        multi_active_subs: warnings.multi_active_subs.len(),
        shops_not_found: warnings.shops_not_found.len(),
        missing_keys: state.secrets.missing(app_id, code).len(),
    }
}

pub async fn get(_: ReportSession, State(state): State<AppState>) -> Result<Json<Meta>, ApiError> {
    let active: Vec<_> = {
        let registry = state.apps.read().unwrap();
        registry
            .sorted()
            .into_iter()
            .filter(|a| a.active)
            .map(|a| (a.id, a.code.clone(), a.config.name.clone(), a.config.icon_url.clone()))
            .collect()
    };
    let mut apps = Vec::new();
    for (id, code, name, icon_url) in active {
        let marks = db::sync_state::get(&state.db, id).await?;
        let live = state.sync_status(id);
        apps.push(AppMeta {
            data_version: store::get(&state, &code).map_or(0, |d| d.data_version),
            sync: SyncMeta {
                events_at: marks.head_at,
                shops_at: db::shops::last_fetch(&state.db, id).await?,
                new_events: live.new_events,
                tail_at: marks.tail_at,
                backfill_done: marks.backfill_done,
                shops_done: live.shops_done,
                shops_total: live.shops_total,
            },
            warning_counts: count_warnings(&state, id, &code),
            sync_error: live.error,
            code,
            name,
            icon_url,
        });
    }
    Ok(Json(Meta { apps }))
}
