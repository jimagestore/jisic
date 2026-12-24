//! `GET /api/meta`: light status of every active app. Clients poll it.

use axum::Json;
use axum::extract::State;
use serde::Serialize;

use super::ApiError;
use super::reviews::LastCrawls;
use crate::apps::AppEntry;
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
    /// Null when the viewer does not have the Settings password.
    warning_counts: Option<WarningCounts>,
    /// Null when the app has no App Store handle.
    reviews: Option<ReviewsMeta>,
    sync_error: Option<String>,
}

#[derive(Serialize)]
struct ReviewsMeta {
    /// Null until our own reviews were read once.
    crawled_at: Option<String>,
    /// Why the last crawl could not read a full list.
    list_note: Option<String>,
    error: Option<String>,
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

async fn reviews_meta(state: &AppState, app: &AppEntry) -> Result<Option<ReviewsMeta>, ApiError> {
    let Some(crawls) = LastCrawls::load(state, app).await? else {
        return Ok(None);
    };
    let errors = state.progress(app.id).reviews.errors;
    Ok(Some(ReviewsMeta {
        crawled_at: crawls.crawled_at(),
        list_note: crawls.list_note(),
        error: errors.first().map(|e| format!("{}: {}", e.handle, e.message)),
    }))
}

pub async fn get(
    session: ReportSession,
    State(state): State<AppState>,
) -> Result<Json<Meta>, ApiError> {
    let active: Vec<AppEntry> = {
        let registry = state.apps.read().unwrap();
        registry.sorted().into_iter().filter(|a| a.active).cloned().collect()
    };
    let mut apps = Vec::new();
    for app in active {
        let marks = db::sync_state::get(&state.db, app.id).await?;
        let live = state.progress(app.id).events;
        let warnings = session.is_settings().then(|| count_warnings(&state, app.id, &app.code));
        apps.push(AppMeta {
            data_version: store::get(&state, &app.code).map_or(0, |d| d.data_version),
            sync: SyncMeta {
                events_at: marks.head_at,
                shops_at: db::shops::last_fetch(&state.db, app.id).await?,
                new_events: live.new_events,
                tail_at: marks.tail_at,
                backfill_done: marks.backfill_done,
                shops_done: live.shops_done,
                shops_total: live.shops_total,
            },
            warning_counts: warnings,
            reviews: reviews_meta(&state, &app).await?,
            sync_error: live.error,
            code: app.code,
            name: app.config.name,
            icon_url: app.config.icon_url,
        });
    }
    Ok(Json(Meta { apps }))
}
