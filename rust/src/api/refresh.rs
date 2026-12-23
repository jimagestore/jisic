//! `POST /api/refresh` and `GET /api/progress`: sync now, and follow the sync live.

use std::convert::Infallible;
use std::time::Duration;

use axum::Json;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use futures_util::stream;
use serde::{Deserialize, Serialize};
use tokio::sync::watch;

use super::ApiError;
use crate::apps::{self, AppEntry};
use crate::auth::{self, ReportSession};
use crate::state::{AppState, SyncStatus};

/// Also keeps a tunnel from closing a quiet connection.
const KEEP_ALIVE: Duration = Duration::from_secs(15);

#[derive(Deserialize)]
pub struct RefreshParams {
    app: String,
    source: Source,
}

/// Reviews will be the second source.
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Source {
    Events,
}

fn active_app(state: &AppState, code: &str) -> Result<AppEntry, ApiError> {
    let app = apps::find(state, code)?;
    if app.active { Ok(app) } else { Err(ApiError::NotFound) }
}

/// Answers at once. The sync loop of the app picks up the request.
pub async fn refresh(
    _: ReportSession,
    State(state): State<AppState>,
    Query(params): Query<RefreshParams>,
) -> Result<StatusCode, ApiError> {
    let app = active_app(&state, &params.app)?;
    let Source::Events = params.source;
    let mut answer = Ok(());
    state.update_sync(app.id, |s| answer = s.request());
    answer.map_err(ApiError::TooSoon)?;
    state.wake.notify_waiters();
    Ok(StatusCode::ACCEPTED)
}

#[derive(Deserialize)]
pub struct ProgressParams {
    app: String,
}

#[derive(Serialize)]
struct Progress {
    events: SyncStatus,
}

/// A stream of progress. With `Accept: application/json` it is one answer, for
/// browsers behind a proxy that holds streams back.
///
/// Following the progress is not activity of the viewer, so it must not keep
/// the session alive. That is why `ReportSession` is not used here.
pub async fn progress(
    State(state): State<AppState>,
    Query(params): Query<ProgressParams>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let token = auth::token_of(&headers).unwrap_or_default().to_owned();
    if state.auth.session(&token, false).is_none() {
        return Err(ApiError::Unauthorized);
    }
    let app = active_app(&state, &params.app)?;
    let wants_json = headers
        .get(header::ACCEPT)
        .is_some_and(|v| v.as_bytes() == b"application/json");
    if wants_json {
        let events = state.sync_status(app.id);
        return Ok(Json(Progress { events }).into_response());
    }

    let mut updates = state.watch_sync(app.id);
    // The first message is the current state.
    updates.mark_changed();
    let stopping = state.stopping.subscribe();
    let messages = stream::unfold((state, token, updates, stopping), next_message);
    let keep_alive = KeepAlive::new().interval(KEEP_ALIVE);
    Ok(Sse::new(messages).keep_alive(keep_alive).into_response())
}

type Follower = (AppState, String, watch::Receiver<SyncStatus>, watch::Receiver<bool>);

/// Waits for a change. Ends the stream when the session is over, the app is
/// deleted or the server stops.
async fn next_message(
    (state, token, mut updates, mut stopping): Follower,
) -> Option<(Result<Event, Infallible>, Follower)> {
    loop {
        tokio::select! {
            changed = updates.changed() => changed.ok()?,
            _ = stopping.wait_for(|stop| *stop) => return None,
            () = tokio::time::sleep(KEEP_ALIVE) => {
                state.auth.session(&token, false)?;
                continue;
            }
        }
        state.auth.session(&token, false)?;
        let events = updates.borrow_and_update().clone();
        let event = Event::default().json_data(Progress { events }).ok()?;
        return Some((Ok(event), (state, token, updates, stopping)));
    }
}
