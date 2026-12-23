//! Fetches the email of shops that have the app. Uninstalled shops are skipped:
//! the API no longer knows them.

use std::collections::HashMap;

use anyhow::Result;
use chrono::{TimeDelta, Utc};

use crate::apps::AppEntry;
use crate::db;
use crate::secrets::SecretKind;
use crate::sources::store_info::{Client, MAX_SHOPS, StoreInfo};
use crate::state::{AppState, SyncStep};
use crate::store;

/// How long to wait before asking again about a shop that failed.
const RETRY_AFTER: TimeDelta = TimeDelta::minutes(20);

/// Handles up to `max_batches` batches, newest shops first.
/// Returns whether shops are left.
pub async fn run(state: &AppState, app: &AppEntry, max_batches: usize) -> Result<bool> {
    let Some(secret) = state.secrets.get(app.id, &app.code, SecretKind::StoreInfoSecret) else {
        return Ok(false);
    };
    let retry_before = db::to_text(Utc::now() - RETRY_AFTER);
    let pending = db::shops::pending(&state.db, app.id, &retry_before).await?;
    let left = pending.len() as u64;
    state.update_sync(app.id, |s| {
        // Start counting again once a round is complete.
        if s.shops_done >= s.shops_total {
            s.shops_done = 0;
        }
        s.shops_total = if left == 0 { 0 } else { s.shops_done + left };
        if left == 0 {
            s.shops_done = 0;
        }
    });
    if pending.is_empty() {
        return Ok(false);
    }

    state.update_sync(app.id, |s| s.enter(SyncStep::Emails));
    let api = Client::new(state, &app.config, &secret);
    let batches = pending.chunks(MAX_SHOPS);
    let total = batches.len();
    for batch in batches.take(max_batches) {
        let domains: Vec<String> = batch.iter().map(|s| s.domain.to_lowercase()).collect();
        let answers = api.fetch_bulk(&domains).await?;
        let by_domain: HashMap<String, &StoreInfo> = answers
            .iter()
            .filter_map(|a| Some((a.shop_domain.as_ref()?.to_lowercase(), a)))
            .collect();
        let missing = StoreInfo {
            shop_domain: None,
            email: None,
            error: Some("UnexpectedError".into()),
            raw_json: "{}".into(),
        };
        let mut tx = state.db.begin().await?;
        for (shop, domain) in batch.iter().zip(&domains) {
            // A shop left out of the answer is asked again later.
            let info = by_domain.get(domain).copied().unwrap_or(&missing);
            db::shops::save(&mut tx, app.id, &shop.shop_id, info).await?;
        }
        tx.commit().await?;
        state.update_sync(app.id, |s| s.shops_done += batch.len() as u64);
    }
    state.update_sync(app.id, |s| s.enter(SyncStep::Updating));
    store::refresh(state, app.id).await?;
    Ok(total > max_batches)
}
