//! Sync loops, one per active app. Reviews have a loop of their own.

pub mod crawl_app_store;
pub mod sync_events;
pub mod sync_shops;

use std::collections::HashMap;
use std::time::Duration;

use anyhow::{Context, Result};
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::task::JoinHandle;
use tokio::time::Instant;

use crate::apps::AppEntry;
use crate::secrets::SecretKind;
use crate::state::{AppState, SyncState, SyncStep};
use crate::{db, settings, store};

/// Store-info batches fetched between two months of history, so that emails do
/// not hold back the history. The rest is fetched when the history is complete.
const BATCHES_DURING_BACKFILL: usize = 1;
/// Small rounds, so that a due sync does not wait for thousands of shops.
const BATCHES: usize = 5;
const MAX_BACKOFF: Duration = Duration::from_secs(600);

/// Starts a loop for every active app, then for each app id received.
pub async fn run(state: AppState, mut start: UnboundedReceiver<i64>) {
    let ids: Vec<i64> = {
        let registry = state.apps.read().unwrap();
        registry.sorted().iter().filter(|a| a.active).map(|a| a.id).collect()
    };
    let mut loops: HashMap<i64, JoinHandle<()>> = HashMap::new();
    for id in ids {
        loops.insert(id, tokio::spawn(app_loop(state.clone(), id)));
    }
    while let Some(id) = start.recv().await {
        // A quick archive + restore must not leave two loops for one app.
        if let Some(old) = loops.remove(&id) {
            old.abort();
            let _ = old.await;
        }
        loops.insert(id, tokio::spawn(app_loop(state.clone(), id)));
    }
}

fn active_app(state: &AppState, app_id: i64) -> Option<AppEntry> {
    let registry = state.apps.read().unwrap();
    registry.by_id(app_id).filter(|a| a.active).cloned()
}

async fn app_loop(state: AppState, app_id: i64) {
    let mut last_forward: Option<Instant> = None;
    let mut failures = 0u32;
    // Ends when the app is archived or deleted.
    while let Some(app) = active_app(&state, app_id) {
        // Registered before the work, so a change made meanwhile is not missed.
        let wake = state.wake.notified();
        tokio::pin!(wake);
        wake.as_mut().enable();

        let result = step(&state, &app, &mut last_forward).await;
        let wait = match result {
            Ok(wait) => {
                failures = 0;
                wait
            }
            Err(e) => {
                failures += 1;
                tracing::error!("{}: sync failed: {e:#}", app.code);
                state.update_sync(app_id, |s| s.fail(format!("{e:#}")));
                (Duration::from_secs(15) * 2u32.pow(failures.min(6) - 1)).min(MAX_BACKOFF)
            }
        };
        if !wait.is_zero() {
            tokio::select! {
                () = tokio::time::sleep(wait) => {}
                () = &mut wake => {}
            }
        }
    }
}

/// Does the most urgent piece of work and returns how long to rest after it.
async fn step(state: &AppState, app: &AppEntry, last_forward: &mut Option<Instant>) -> Result<Duration> {
    let general = settings::load(&state.db).await?;
    let interval = Duration::from_secs(u64::from(general.sync_interval_minutes) * 60);
    let requested = state.progress(app.id).events.state == SyncState::Queued;
    let Some(token) = state.secrets.get(app.id, &app.code, SecretKind::PartnerToken) else {
        // Reported as a missing key; saving a key wakes this loop.
        if requested {
            state.update_sync(app.id, |s| s.fail("the Partner API token is missing".into()));
        }
        return Ok(interval);
    };
    let api = crate::sources::partner_api::Client::new(
        state,
        &app.config,
        &token,
        &general.partner_api_version,
    );
    let backfill_done = show_history(state, app).await?;

    if requested || last_forward.is_none_or(|at| at.elapsed() >= interval) {
        // Stays empty after an error, so that the next step tries again.
        *last_forward = None;
        state.update_sync(app.id, |s| s.start(db::now()));
        sync_events::forward(state, app, &api).await.context("Partner API")?;
        *last_forward = Some(Instant::now());
        show_history(state, app).await?;
        state.update_sync(app.id, |s| s.enter(SyncStep::Updating));
        store::refresh(state, app.id).await?;
        let batches = if backfill_done { BATCHES } else { BATCHES_DURING_BACKFILL };
        sync_shops::run(state, app, batches).await.context("Store-info")?;
        state.update_sync(app.id, |s| s.finish());
        return Ok(Duration::ZERO);
    }

    if !backfill_done {
        sync_events::backward(state, app, &api).await.context("Partner API")?;
        show_history(state, app).await?;
        store::refresh(state, app.id).await?;
        sync_shops::run(state, app, BATCHES_DURING_BACKFILL).await.context("Store-info")?;
        state.update_sync(app.id, |s| s.recover());
        return Ok(Duration::ZERO);
    }

    let left = sync_shops::run(state, app, BATCHES).await.context("Store-info")?;
    state.update_sync(app.id, |s| s.recover());
    if left {
        return Ok(Duration::ZERO);
    }
    let elapsed = last_forward.map_or(interval, |at| at.elapsed());
    Ok(interval.saturating_sub(elapsed).max(Duration::from_secs(1)))
}

/// Publishes how far back the history goes. Returns whether it is complete.
async fn show_history(state: &AppState, app: &AppEntry) -> Result<bool> {
    let marks = db::sync_state::get(&state.db, app.id).await?;
    let to = marks.tail_at.filter(|_| !marks.backfill_done);
    // The day is enough: "2025-03-01".
    let to = to.map(|at| at.chars().take(10).collect());
    state.update_sync(app.id, |s| s.backfill_to = to);
    Ok(marks.backfill_done)
}
