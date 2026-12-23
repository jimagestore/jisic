//! Pulls raw events into the DB. Nothing is computed here. Rows that already
//! exist are skipped, so fetching a range twice is safe.

use anyhow::{Context, Result};
use chrono::{DateTime, Months, TimeDelta, Utc};

use crate::apps::AppEntry;
use crate::db;
use crate::db::sync_state::SyncState;
use crate::sources::SourceError;
use crate::sources::partner_api::Client;
use crate::state::AppState;

/// Shopify may record an event a little late.
const OVERLAP: TimeDelta = TimeDelta::hours(1);

fn parse(text: &str) -> Result<DateTime<Utc>> {
    let at = DateTime::parse_from_rfc3339(text).with_context(|| format!("Bad sync time {text}"))?;
    Ok(at.to_utc())
}

fn month_before(at: DateTime<Utc>) -> DateTime<Utc> {
    at.checked_sub_months(Months::new(1)).unwrap_or(at)
}

/// Fetches every page of a range. `next` is the sync state to store together
/// with the last page: until then a restart fetches the whole range again.
/// `on_page` gets the number of events added so far.
/// Returns (events received, events added).
async fn fetch_range(
    state: &AppState,
    app: &AppEntry,
    api: &Client<'_>,
    (min, max): (DateTime<Utc>, DateTime<Utc>),
    next: impl Fn(SyncState) -> SyncState,
    on_page: impl Fn(u64),
) -> Result<(usize, u64), anyhow::Error> {
    let (mut received, mut added) = (0, 0);
    let mut after: Option<String> = None;
    loop {
        let page = api.fetch_events_page(Some(min), max, after.as_deref()).await?;
        received += page.events.len();
        let mut tx = state.db.begin().await?;
        added += db::events::insert(&mut tx, app.id, &page.events).await?;
        if page.next.is_none() {
            let current = db::sync_state::get(&mut *tx, app.id).await?;
            db::sync_state::set(&mut *tx, app.id, &next(current)).await?;
        }
        tx.commit().await?;
        on_page(added);
        match page.next {
            Some(cursor) => after = Some(cursor),
            None => return Ok((received, added)),
        }
    }
}

/// New events since the last sync. The first run takes the latest month.
pub async fn forward(state: &AppState, app: &AppEntry, api: &Client<'_>) -> Result<()> {
    let now = Utc::now();
    let current = db::sync_state::get(&state.db, app.id).await?;
    let min = match &current.head_at {
        Some(head) => parse(head)? - OVERLAP,
        None => month_before(now),
    };
    let next = |old: SyncState| SyncState {
        head_at: Some(db::to_text(now)),
        tail_at: old.tail_at.or_else(|| Some(db::to_text(min))),
        ..old
    };
    let on_page = |added| state.update_sync(app.id, |s| s.new_events = added);
    let (_, added) = fetch_range(state, app, api, (min, now), next, on_page).await?;
    tracing::info!("{}: {added} new events", app.code);
    Ok(())
}

/// One more month of history, or marks the history as complete.
pub async fn backward(state: &AppState, app: &AppEntry, api: &Client<'_>) -> Result<()> {
    let current = db::sync_state::get(&state.db, app.id).await?;
    let tail = parse(current.tail_at.as_deref().context("No tail time yet")?)?;
    let min = month_before(tail);
    let next = |old| SyncState {
        tail_at: Some(db::to_text(min)),
        ..old
    };
    let result = fetch_range(state, app, api, (min, tail), next, |_| {}).await;
    let done = match result {
        // An empty month is not the end: ask whether anything older exists.
        Ok((0, _)) => !api.has_events_before(min).await?,
        Ok((_, added)) => {
            tracing::info!("{}: history back to {}, {added} events", app.code, min.date_naive());
            false
        }
        Err(e) => match e.downcast_ref::<SourceError>() {
            Some(SourceError::PastRetention(message)) => {
                tracing::warn!("{}: Shopify keeps no events before {tail}: {message}", app.code);
                true
            }
            // Any other error is never the end of history.
            _ => return Err(e),
        },
    };
    if done {
        let current = db::sync_state::get(&state.db, app.id).await?;
        let complete = SyncState {
            backfill_done: true,
            ..current
        };
        db::sync_state::set(&state.db, app.id, &complete).await?;
        tracing::info!("{}: history complete", app.code);
    }
    Ok(())
}
