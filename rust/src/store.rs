//! Compact events in RAM, one set per active app, built from raw rows.
//!
//! `AppData` never changes in place: a change makes a new one that shares the
//! unchanged parts. A request keeps the `Arc` it started with, so counting
//! needs no lock.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use anyhow::Result;
use chrono::DateTime;
use serde::Serialize;
use sqlx::SqlitePool;

use crate::apps::{self, AppEntry};
use crate::counting::{
    self, Event, IdMap, IdSet, Kind, NO_CHARGE, NO_PLAN, NO_SUB, Plans, RawEvent, RawKind,
};
use crate::db;
use crate::db::events::EventRow;
use crate::state::AppState;

/// A one-time charge and a subscription may share a name but match different lists.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
pub struct ChargeName {
    pub name: String,
    pub one_time: bool,
}

/// Index <-> raw value tables. An index never changes while the app is loaded.
#[derive(Debug, Clone, Default)]
pub struct Ids {
    pub shop_ids: Vec<String>,
    /// Latest known domain of each merchant.
    pub domains: Vec<String>,
    pub charge_names: Vec<ChargeName>,
    shops: HashMap<String, u32>,
    charges: HashMap<ChargeName, u16>,
    subs: HashMap<String, u32>,
}

impl Ids {
    pub fn shop(&self, shop_id: &str) -> Option<u32> {
        self.shops.get(shop_id).copied()
    }

    fn add_shop(&mut self, shop_id: &str, domain: &str) -> u32 {
        if let Some(&i) = self.shops.get(shop_id) {
            let known = &mut self.domains[i as usize];
            if known != domain {
                *known = domain.to_owned();
            }
            return i;
        }
        let i = self.shop_ids.len() as u32;
        self.shop_ids.push(shop_id.to_owned());
        self.domains.push(domain.to_owned());
        self.shops.insert(shop_id.to_owned(), i);
        i
    }

    fn add_charge(&mut self, name: &str, one_time: bool) -> u16 {
        let key = ChargeName {
            name: name.to_owned(),
            one_time,
        };
        if let Some(&i) = self.charges.get(&key) {
            return i;
        }
        let Some(i) = u16::try_from(self.charge_names.len())
            .ok()
            .filter(|&i| i != NO_CHARGE)
        else {
            return NO_CHARGE;
        };
        self.charge_names.push(key.clone());
        self.charges.insert(key, i);
        i
    }

    fn add_sub(&mut self, charge_id: &str) -> u32 {
        let next = self.subs.len() as u32;
        *self.subs.entry(charge_id.to_owned()).or_insert(next)
    }
}

/// Things in the data that make numbers unreliable.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct DataWarnings {
    pub unmatched_charges: Vec<UnmatchedCharge>,
    pub multi_active_subs: Vec<MultiActiveSubs>,
    pub shops_not_found: Vec<ShopNotFound>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct UnmatchedCharge {
    pub name: String,
    pub one_time: bool,
    pub events: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MultiActiveSubs {
    pub shop: String,
    pub subs: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ShopNotFound {
    pub shop: String,
    pub error: String,
}

#[derive(Debug, Clone)]
pub struct AppData {
    pub app_id: i64,
    /// Sorted by time.
    pub events: Arc<Vec<Event>>,
    pub ids: Arc<Ids>,
    pub plans: Arc<Plans>,
    /// (merchant, email)
    pub emails: Arc<Vec<(u32, String)>>,
    pub excluded: Arc<IdSet>,
    pub not_found: Arc<Vec<ShopNotFound>>,
    pub warnings: Arc<DataWarnings>,
    pub last_id: i64,
    /// Goes up only when numbers may differ, so clients know when to reload.
    pub data_version: u64,
}

/// Active apps by code.
#[derive(Debug, Default)]
pub struct Store {
    apps: HashMap<String, Arc<AppData>>,
}

pub fn get(state: &AppState, code: &str) -> Option<Arc<AppData>> {
    state.store.read().unwrap().apps.get(code).cloned()
}

fn put(state: &AppState, code: &str, data: AppData) {
    let mut store = state.store.write().unwrap();
    store.apps.insert(code.to_owned(), Arc::new(data));
}

pub fn remove_app(state: &AppState, code: &str) {
    state.store.write().unwrap().apps.remove(code);
}

/// Groups raw rows by merchant and prepares each merchant. The result is sorted.
fn to_events(rows: &[EventRow], ids: &mut Ids) -> Vec<Event> {
    let mut by_merchant: IdMap<Vec<RawEvent>> = IdMap::default();
    for row in rows {
        // Domains are kept even for event types that are not counted.
        let merchant = ids.add_shop(&row.shop_id, &row.domain);
        if row.charge_test == Some(true) {
            continue;
        }
        let Some(kind) = RawKind::from_api(&row.event_type) else {
            continue;
        };
        let Ok(at) = DateTime::parse_from_rfc3339(&row.occurred_at) else {
            tracing::warn!("Event {} has an invalid time, skipped", row.id);
            continue;
        };
        let charge = match &row.charge_name {
            Some(name) => ids.add_charge(name, kind == RawKind::OneTime),
            None => NO_CHARGE,
        };
        let sub = if kind.is_sub() {
            ids.add_sub(&row.charge_id)
        } else {
            NO_SUB
        };
        by_merchant.entry(merchant).or_default().push(RawEvent {
            merchant,
            kind,
            at: at.timestamp(),
            charge,
            sub,
        });
    }
    let mut merchants: Vec<_> = by_merchant.into_iter().collect();
    merchants.sort_unstable_by_key(|(merchant, _)| *merchant);
    let mut events: Vec<Event> = merchants
        .iter()
        .flat_map(|(_, raw)| counting::prepare(raw))
        .collect();
    events.sort_by_key(|e| e.t);
    events
}

fn find_warnings(
    events: &[Event],
    ids: &Ids,
    plans: &Plans,
    excluded: &IdSet,
    not_found: &[ShopNotFound],
) -> DataWarnings {
    let mut unmatched: HashMap<u16, u32> = HashMap::new();
    // subscription -> (merchant, running total)
    let mut subs: IdMap<(u32, i32)> = IdMap::default();
    for e in events {
        if e.charge == NO_CHARGE || excluded.contains(&e.merchant) {
            continue;
        }
        let plan = plans.of_charge(e.charge);
        if plan == NO_PLAN {
            *unmatched.entry(e.charge).or_default() += 1;
        }
        if matches!(e.kind, Kind::SubOn | Kind::SubOff) && !plans.is_free(plan) {
            subs.entry(e.sub).or_insert((e.merchant, 0)).1 += i32::from(e.delta);
        }
    }
    let mut active: IdMap<u32> = IdMap::default();
    for (merchant, total) in subs.into_values() {
        if total > 0 {
            *active.entry(merchant).or_default() += 1;
        }
    }

    let mut unmatched_charges: Vec<_> = unmatched
        .into_iter()
        .map(|(charge, events)| {
            let ChargeName { name, one_time } = ids.charge_names[usize::from(charge)].clone();
            UnmatchedCharge {
                name,
                one_time,
                events,
            }
        })
        .collect();
    unmatched_charges.sort_by(|a, b| (b.events, &a.name).cmp(&(a.events, &b.name)));
    let mut multi_active_subs: Vec<_> = active
        .into_iter()
        .filter(|(_, subs)| *subs > 1)
        .map(|(merchant, subs)| MultiActiveSubs {
            shop: ids.domains[merchant as usize].clone(),
            subs,
        })
        .collect();
    multi_active_subs.sort_by(|a, b| (b.subs, &a.shop).cmp(&(a.subs, &b.shop)));
    DataWarnings {
        unmatched_charges,
        multi_active_subs,
        shops_not_found: not_found.to_vec(),
    }
}

async fn load_shops(
    db: &SqlitePool,
    app_id: i64,
    ids: &Ids,
) -> Result<(Vec<(u32, String)>, Vec<ShopNotFound>)> {
    let emails = db::shops::emails(db, app_id)
        .await?
        .into_iter()
        .filter_map(|(shop_id, email)| Some((ids.shop(&shop_id)?, email)))
        .collect();
    let not_found = db::shops::not_found(db, app_id)
        .await?
        .into_iter()
        .map(|(_, shop, error)| ShopNotFound { shop, error })
        .collect();
    Ok((emails, not_found))
}

/// Builds everything about an app from the DB.
pub async fn load_app(db: &SqlitePool, app: &AppEntry) -> Result<AppData> {
    let rows = db::events::all(db, app.id).await?;
    let last_id = rows.iter().map(|r| r.id).max().unwrap_or(0);
    let mut ids = Ids::default();
    let events = to_events(&rows, &mut ids);
    let (emails, not_found) = load_shops(db, app.id, &ids).await?;
    let plans = apps::build_plans(&app.config, &app.compiled, &ids.charge_names);
    let excluded = apps::compute_excluded(&app.compiled, &emails);
    let warnings = find_warnings(&events, &ids, &plans, &excluded, &not_found);
    Ok(AppData {
        app_id: app.id,
        events: Arc::new(events),
        ids: Arc::new(ids),
        plans: Arc::new(plans),
        emails: Arc::new(emails),
        excluded: Arc::new(excluded),
        not_found: Arc::new(not_found),
        warnings: Arc::new(warnings),
        last_id,
        // Time based, so it differs from any value a client got before a restart.
        data_version: chrono::Utc::now().timestamp().unsigned_abs(),
    })
}

pub async fn load_all(state: &AppState) -> Result<()> {
    let active: Vec<AppEntry> = {
        let registry = state.apps.read().unwrap();
        registry.sorted().into_iter().filter(|a| a.active).cloned().collect()
    };
    for app in active {
        add_app(state, &app).await?;
    }
    Ok(())
}

pub async fn add_app(state: &AppState, app: &AppEntry) -> Result<()> {
    let data = load_app(&state.db, app).await?;
    tracing::info!("{}: {} events in RAM", app.code, data.events.len());
    put(state, &app.code, data);
    Ok(())
}

/// Swaps plans and excluded shops after a config change. The caller holds `write`.
pub fn apply_config(state: &AppState, app: &AppEntry) {
    if let Some(old) = get(state, &app.code) {
        let next = with_config((*old).clone(), app);
        put(state, &app.code, bump_if_changed(&old, next));
    }
}

fn with_config(mut data: AppData, app: &AppEntry) -> AppData {
    let plans = apps::build_plans(&app.config, &app.compiled, &data.ids.charge_names);
    let excluded = apps::compute_excluded(&app.compiled, &data.emails);
    data.warnings = Arc::new(find_warnings(
        &data.events,
        &data.ids,
        &plans,
        &excluded,
        &data.not_found,
    ));
    data.plans = Arc::new(plans);
    data.excluded = Arc::new(excluded);
    data
}

fn bump_if_changed(old: &AppData, mut new: AppData) -> AppData {
    let same = (Arc::ptr_eq(&old.events, &new.events) || old.events == new.events)
        && old.plans == new.plans
        && old.excluded == new.excluded;
    if !same {
        new.data_version = old.data_version + 1;
    }
    new
}

/// Brings one app up to date with the DB after a sync. Merchants that got new
/// rows are prepared again from all of their raw rows.
pub async fn refresh(state: &AppState, app_id: i64) -> Result<()> {
    let _guard = state.write.lock().await;
    let Some(app) = state.apps.read().unwrap().by_id(app_id).cloned() else {
        return Ok(());
    };
    let Some(old) = get(state, &app.code) else {
        return Ok(());
    };
    let mut data = (*old).clone();

    let new_rows = db::events::after(&state.db, app_id, old.last_id).await?;
    if let Some(last_id) = new_rows.iter().map(|r| r.id).max() {
        let mut ids = (*old.ids).clone();
        let shops: HashSet<&str> = new_rows.iter().map(|r| r.shop_id.as_str()).collect();
        let shops: Vec<&str> = shops.into_iter().collect();
        let rows = db::events::of_shops(&state.db, app_id, &shops).await?;
        let fresh = to_events(&rows, &mut ids);
        let touched: IdSet = shops.iter().filter_map(|s| ids.shop(s)).collect();
        let mut events: Vec<Event> = old
            .events
            .iter()
            .filter(|e| !touched.contains(&e.merchant))
            .copied()
            .collect();
        events.extend(fresh);
        events.sort_by_key(|e| e.t);
        data.events = Arc::new(events);
        data.ids = Arc::new(ids);
        data.last_id = last_id;
    }

    let (emails, not_found) = load_shops(&state.db, app_id, &data.ids).await?;
    data.emails = Arc::new(emails);
    data.not_found = Arc::new(not_found);
    let next = with_config(data, &app);
    put(state, &app.code, bump_if_changed(&old, next));
    Ok(())
}
