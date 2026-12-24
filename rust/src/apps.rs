//! App registry and app configs, editable while the server runs.

use std::collections::HashMap;
use std::path::Path;

use anyhow::{Context, Result};
use regex::{Regex, RegexBuilder};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::api::ApiError;
use crate::counting::{Cycle, IdSet, NO_PLAN, Pack, Plan, Plans};
use crate::db;
use crate::secrets::{self, SecretKind};
use crate::state::AppState;
use crate::store::{self, ChargeName};

/// The only field a shop can be excluded by. The name comes from jisrot.
pub const EXCLUDING_FIELD: &str = "Shop email";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppConfig {
    pub name: String,
    pub partner_id: String,
    pub partner_app_id: String,
    pub store_info_base_url: String,
    #[serde(default)]
    pub icon_url: String,
    #[serde(default)]
    pub case_sensitive_regex: bool,
    #[serde(default)]
    pub pricing: Pricing,
    #[serde(default)]
    pub excluding: Excluding,
    #[serde(default)]
    pub reviews: Reviews,
}

/// App Store pages to read reviews from. A handle is the part of the link after
/// `apps.shopify.com/`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Reviews {
    /// Empty: the reviews of this app are not read.
    #[serde(default)]
    pub app_store_handle: String,
    #[serde(default)]
    pub competitors: Vec<Competitor>,
    /// Used to guess why a review is bad.
    #[serde(default)]
    pub bad_reasons: Vec<BadReason>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BadReason {
    /// Kept with the reviews, so it never changes. Empty for a new reason: the
    /// server makes a code that was never used before.
    #[serde(default)]
    pub code: String,
    pub name: String,
    pub regex_pattern: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Competitor {
    pub handle: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pricing {
    #[serde(default = "default_yearly")]
    pub yearly_regex_pattern: String,
    #[serde(default)]
    pub subscriptions: Vec<PricingUnit>,
    #[serde(default)]
    pub one_times: Vec<PricingUnit>,
}

fn default_yearly() -> String {
    "Year".into()
}

impl Default for Pricing {
    fn default() -> Self {
        Self {
            yearly_regex_pattern: default_yearly(),
            subscriptions: Vec::new(),
            one_times: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PricingUnit {
    pub code: String,
    pub name: String,
    pub regex_pattern: String,
    /// Price per month, also for yearly plans. 0 means a free plan.
    pub price: f64,
    pub currency: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Excluding {
    pub excluding_field: String,
    /// Empty: no shop is excluded.
    pub excluding_pattern: String,
}

impl Default for Excluding {
    fn default() -> Self {
        Self {
            excluding_field: EXCLUDING_FIELD.into(),
            excluding_pattern: String::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FieldError {
    pub field: String,
    pub message: String,
}

impl FieldError {
    pub fn new(field: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            field: field.into(),
            message: message.into(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Compiled {
    subs: Vec<Regex>,
    packs: Vec<Regex>,
    yearly: Regex,
    excluding: Option<Regex>,
    /// In the order of `reviews.bad_reasons`.
    pub bad_reasons: Vec<Regex>,
}

#[derive(Debug, Clone)]
pub struct AppEntry {
    pub id: i64,
    pub code: String,
    pub active: bool,
    pub version: i64,
    pub config: AppConfig,
    pub compiled: Compiled,
}

/// Every app, active or archived, by code.
#[derive(Debug, Default)]
pub struct Registry {
    pub apps: HashMap<String, AppEntry>,
}

impl Registry {
    pub fn by_id(&self, id: i64) -> Option<&AppEntry> {
        self.apps.values().find(|a| a.id == id)
    }

    /// In the order the apps were created.
    pub fn sorted(&self) -> Vec<&AppEntry> {
        let mut apps: Vec<_> = self.apps.values().collect();
        apps.sort_by_key(|a| a.id);
        apps
    }
}

pub fn valid_code(code: &str) -> bool {
    (1..=32).contains(&code.len())
        && code
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

/// Short reason from a regex error, without the multi-line drawing.
fn regex_reason(e: &regex::Error) -> String {
    let text = e.to_string();
    let last = text.lines().last().unwrap_or_default();
    last.trim().trim_start_matches("error: ").to_owned()
}

/// Takes the handle out of a pasted App Store link. Other text is only trimmed.
fn to_handle(text: &str) -> String {
    let text = text.trim();
    let after_host = text.split_once("apps.shopify.com/").map_or(text, |(_, path)| path);
    after_host.split(['/', '?', '#']).next().unwrap_or_default().to_owned()
}

pub fn valid_handle(handle: &str) -> bool {
    !handle.is_empty()
        && handle.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn check_reviews(reviews: &mut Reviews, errors: &mut Vec<FieldError>) {
    let own = to_handle(&reviews.app_store_handle);
    let mut seen: Vec<String> = Vec::new();
    let mut check = |field: String, handle: &str| {
        let problem = if handle.is_empty() {
            "Enter a handle."
        } else if !valid_handle(handle) {
            "Lowercase letters, numbers and hyphens only."
        } else if seen.iter().any(|s| s == handle) {
            "This handle is already used."
        } else {
            seen.push(handle.to_owned());
            return;
        };
        errors.push(FieldError::new(field, problem));
    };
    if !own.is_empty() {
        check("reviews.app_store_handle".into(), &own);
    }
    for (i, competitor) in reviews.competitors.iter_mut().enumerate() {
        competitor.handle = to_handle(&competitor.handle);
        check(format!("reviews.competitors[{i}].handle"), &competitor.handle);
    }
    reviews.app_store_handle = own;
}

fn check_reasons(reasons: &mut [BadReason], errors: &mut Vec<FieldError>) {
    for i in 0..reasons.len() {
        let (before, rest) = reasons.split_at_mut(i);
        let reason = &mut rest[0];
        reason.name = reason.name.trim().to_owned();
        if reason.code.is_empty() {
            reason.code = format!("r_{:08x}", rand::random::<u32>());
        }
        let problem = if reason.name.is_empty() {
            "Enter a name."
        } else if before.iter().any(|other| other.code == reason.code) {
            // Only an imported file can do this: the code is not on the page.
            "Another reason has the same code."
        } else {
            continue;
        };
        errors.push(FieldError::new(format!("reviews.bad_reasons[{i}].name"), problem));
    }
}

/// Checks a config and compiles its patterns. Errors point to the exact field.
pub fn validate(json: Value) -> std::result::Result<(AppConfig, Compiled), Vec<FieldError>> {
    let mut config: AppConfig = serde_json::from_value(json)
        .map_err(|e| vec![FieldError::new("", format!("Invalid config: {e}"))])?;
    let mut errors = Vec::new();

    for text in [
        &mut config.name,
        &mut config.partner_id,
        &mut config.partner_app_id,
        &mut config.store_info_base_url,
        &mut config.icon_url,
    ] {
        *text = text.trim().to_owned();
    }
    if config.name.is_empty() {
        errors.push(FieldError::new("name", "Enter a name."));
    }
    for (field, value) in [
        ("partner_id", &config.partner_id),
        ("partner_app_id", &config.partner_app_id),
    ] {
        if value.is_empty() || !value.bytes().all(|b| b.is_ascii_digit()) {
            errors.push(FieldError::new(
                field,
                "Digits only, copied from the Partner Dashboard URL.",
            ));
        }
    }
    config.store_info_base_url = config.store_info_base_url.trim_end_matches('/').to_owned();
    match reqwest::Url::parse(&config.store_info_base_url) {
        Ok(u) if u.scheme() != "https" || u.host_str().is_none() => errors.push(FieldError::new(
            "store_info_base_url",
            "Must start with https://",
        )),
        Ok(u) if u.path() != "/" || u.query().is_some() || u.fragment().is_some() => errors.push(
            FieldError::new("store_info_base_url", "Only the domain, without a path."),
        ),
        Ok(_) => {}
        Err(_) => errors.push(FieldError::new("store_info_base_url", "Invalid URL.")),
    }
    if !config.icon_url.is_empty()
        && !reqwest::Url::parse(&config.icon_url).is_ok_and(|u| u.scheme() == "https")
    {
        errors.push(FieldError::new("icon_url", "Must be an https:// link."));
    }
    check_reviews(&mut config.reviews, &mut errors);
    check_reasons(&mut config.reviews.bad_reasons, &mut errors);

    let ignore_case = !config.case_sensitive_regex;
    let mut compile = |field: String, pattern: &str| -> Option<Regex> {
        if pattern.is_empty() {
            errors.push(FieldError::new(field, "Enter a pattern."));
            return None;
        }
        match RegexBuilder::new(pattern).case_insensitive(ignore_case).build() {
            Ok(re) => Some(re),
            Err(e) => {
                let message = format!("Invalid regex: {}.", regex_reason(&e));
                errors.push(FieldError::new(field, message));
                None
            }
        }
    };
    let mut compile_all = |list: &str, units: &[PricingUnit]| -> Vec<Option<Regex>> {
        units
            .iter()
            .enumerate()
            .map(|(i, u)| {
                let field = format!("pricing.{list}[{i}].regex_pattern");
                compile(field, &u.regex_pattern)
            })
            .collect()
    };
    let subs = compile_all("subscriptions", &config.pricing.subscriptions);
    let packs = compile_all("one_times", &config.pricing.one_times);
    let yearly = compile(
        "pricing.yearly_regex_pattern".into(),
        &config.pricing.yearly_regex_pattern,
    );
    let excluding = match config.excluding.excluding_pattern.as_str() {
        "" => None,
        pattern => compile("excluding.excluding_pattern".into(), pattern),
    };

    let bad_reasons: Vec<Option<Regex>> = config
        .reviews
        .bad_reasons
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let field = format!("reviews.bad_reasons[{i}].regex_pattern");
            compile(field, &r.regex_pattern)
        })
        .collect();

    if config.excluding.excluding_field != EXCLUDING_FIELD {
        errors.push(FieldError::new(
            "excluding.excluding_field",
            format!("Only \"{EXCLUDING_FIELD}\" is supported."),
        ));
    }
    for (list, units) in [
        ("subscriptions", &config.pricing.subscriptions),
        ("one_times", &config.pricing.one_times),
    ] {
        for (i, u) in units.iter().enumerate() {
            let field = |name: &str| format!("pricing.{list}[{i}].{name}");
            if u.code.trim().is_empty() {
                errors.push(FieldError::new(field("code"), "Enter a code."));
            } else if units[..i].iter().any(|other| other.code == u.code) {
                errors.push(FieldError::new(field("code"), "This code is already used."));
            }
            if u.name.trim().is_empty() {
                errors.push(FieldError::new(field("name"), "Enter a name."));
            }
            if !u.price.is_finite() || u.price < 0.0 {
                errors.push(FieldError::new(field("price"), "Must be 0 or more."));
            }
        }
    }

    let Some(yearly) = yearly.filter(|_| errors.is_empty()) else {
        return Err(errors);
    };
    let compiled = Compiled {
        subs: subs.into_iter().flatten().collect(),
        packs: packs.into_iter().flatten().collect(),
        yearly,
        excluding,
        bad_reasons: bad_reasons.into_iter().flatten().collect(),
    };
    Ok((config, compiled))
}

/// Finds the plan or pack of every charge name, in config order.
/// Returns `charge_plan` and the names that match nothing.
pub fn map_charges(compiled: &Compiled, names: &[ChargeName]) -> (Vec<u16>, Vec<ChargeName>) {
    let mut unmatched = Vec::new();
    let table = names
        .iter()
        .map(|charge| {
            let patterns = if charge.one_time {
                &compiled.packs
            } else {
                &compiled.subs
            };
            let Some(i) = patterns.iter().position(|re| re.is_match(&charge.name)) else {
                unmatched.push(charge.clone());
                return NO_PLAN;
            };
            let index = if charge.one_time {
                i
            } else {
                plan_index(i, compiled.yearly.is_match(&charge.name))
            };
            u16::try_from(index).unwrap_or(NO_PLAN)
        })
        .collect();
    (table, unmatched)
}

/// `Plans::subs` holds the monthly then the yearly version of each plan.
fn plan_index(config_index: usize, yearly: bool) -> usize {
    config_index * 2 + usize::from(yearly)
}

pub fn build_plans(config: &AppConfig, compiled: &Compiled, names: &[ChargeName]) -> Plans {
    let subs = config
        .pricing
        .subscriptions
        .iter()
        .flat_map(|u| {
            [Cycle::Monthly, Cycle::Yearly].map(|cycle| Plan {
                code: u.code.clone(),
                name: u.name.clone(),
                cycle,
                monthly_price: u.price,
            })
        })
        .collect();
    let packs = config
        .pricing
        .one_times
        .iter()
        .map(|u| Pack {
            code: u.code.clone(),
            name: u.name.clone(),
        })
        .collect();
    Plans::new(subs, packs, map_charges(compiled, names).0)
}

/// Merchants whose email matches the excluding pattern.
pub fn compute_excluded(compiled: &Compiled, emails: &[(u32, String)]) -> IdSet {
    let Some(re) = &compiled.excluding else {
        return IdSet::default();
    };
    emails
        .iter()
        .filter(|(_, email)| re.is_match(email))
        .map(|(merchant, _)| *merchant)
        .collect()
}

/// Reads every app and its active config from the DB.
pub async fn load(state: &AppState) -> Result<()> {
    let mut apps = HashMap::new();
    for row in db::apps::all(&state.db).await? {
        let json = serde_json::from_str(&row.config_json)
            .with_context(|| format!("Config of app {} is not JSON", row.code))?;
        match validate(json) {
            Ok((config, compiled)) => {
                let entry = AppEntry {
                    id: row.id,
                    code: row.code.clone(),
                    active: row.status == "active",
                    version: row.version,
                    config,
                    compiled,
                };
                apps.insert(row.code, entry);
            }
            Err(e) => anyhow::bail!("Config of app {} is invalid: {e:?}", row.code),
        }
    }
    state.apps.write().unwrap().apps = apps;
    Ok(())
}

pub fn find(state: &AppState, code: &str) -> Result<AppEntry, ApiError> {
    let registry = state.apps.read().unwrap();
    registry.apps.get(code).cloned().ok_or(ApiError::NotFound)
}

/// Creates an app from checked input and starts syncing it.
pub async fn create(
    state: &AppState,
    code: &str,
    config_json: Value,
    keys: &[(SecretKind, String)],
    actor: &str,
) -> Result<AppEntry, ApiError> {
    let mut errors = Vec::new();
    if !valid_code(code) {
        errors.push(FieldError::new(
            "code",
            "Lowercase letters, numbers and _ only, up to 32 characters.",
        ));
    } else if state.apps.read().unwrap().apps.contains_key(code) {
        errors.push(FieldError::new("code", "This code is already used."));
    }
    let valid = validate(config_json).map_err(|e| errors.extend(e)).ok();
    let Some((config, compiled)) = valid.filter(|_| errors.is_empty()) else {
        return Err(ApiError::Invalid(errors));
    };
    for (kind, value) in keys {
        if let Err(message) = secrets::check(state, &config, *kind, value).await {
            errors.push(FieldError::new(kind.as_str(), message));
        }
    }
    if !errors.is_empty() {
        return Err(ApiError::Invalid(errors));
    }
    insert(state, code, config, compiled, keys, actor).await
}

async fn insert(
    state: &AppState,
    code: &str,
    config: AppConfig,
    compiled: Compiled,
    keys: &[(SecretKind, String)],
    actor: &str,
) -> Result<AppEntry, ApiError> {
    let _guard = state.write.lock().await;
    if state.apps.read().unwrap().apps.contains_key(code) {
        return Err(ApiError::field("code", "This code is already used."));
    }
    let json = serde_json::to_string(&config)?;
    let mut tx = state.db.begin().await?;
    let id = db::apps::insert(&mut *tx, code, actor).await?;
    let version = db::apps::add_version(&mut tx, id, &json, actor).await?;
    for (kind, value) in keys {
        state.secrets.save(&mut *tx, id, *kind, value).await?;
    }
    db::audit::log(&mut *tx, actor, "app.create", Some(id), code).await?;
    tx.commit().await?;

    for (kind, value) in keys {
        state.secrets.remember(id, *kind, value);
    }
    let entry = AppEntry {
        id,
        code: code.to_owned(),
        active: true,
        version,
        config,
        compiled,
    };
    add_to_registry(state, entry.clone());
    store::add_app(state, &entry).await?;
    let _ = state.start_app.send(id);
    Ok(entry)
}

fn add_to_registry(state: &AppState, entry: AppEntry) {
    let mut registry = state.apps.write().unwrap();
    registry.apps.insert(entry.code.clone(), entry);
}

/// Creates one app per `<code>.json`. Does nothing when the DB already has an app.
pub async fn seed(state: &AppState, folder: &Path) -> Result<()> {
    if !state.apps.read().unwrap().apps.is_empty() {
        tracing::info!("The DB already has apps, seed skipped");
        return Ok(());
    }
    let mut files: Vec<_> = std::fs::read_dir(folder)
        .with_context(|| format!("Cannot read seed folder {}", folder.display()))?
        .filter_map(|f| Some(f.ok()?.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    files.sort();
    for path in files {
        let code = path.file_stem().unwrap_or_default().to_string_lossy();
        let json = serde_json::from_str(&std::fs::read_to_string(&path)?)
            .with_context(|| format!("{} is not JSON", path.display()))?;
        create(state, &code, json, &[], "seed")
            .await
            .map_err(|e| anyhow::anyhow!("Cannot seed {}: {e:?}", path.display()))?;
        tracing::info!("Seeded app {code}");
    }
    Ok(())
}

#[derive(Debug, Serialize)]
pub struct PreviewCharge {
    pub name: String,
    pub one_time: bool,
    pub events: u32,
    /// Label of the matching plan or pack, or null.
    pub matched: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Preview {
    /// Unmatched names first, then by number of events.
    pub charges: Vec<PreviewCharge>,
    pub unmatched: usize,
    pub excluded: usize,
    /// Number of excluded shops with the config in use.
    pub excluded_now: usize,
}

/// Applies a config to the live data without saving anything.
pub async fn preview(state: &AppState, code: &str, json: Value) -> Result<Preview, ApiError> {
    let entry = find(state, code)?;
    let (config, compiled) = validate(json).map_err(ApiError::Invalid)?;
    // An archived app is not in the store, so read it from the DB.
    let data = match store::get(state, code) {
        Some(data) => data,
        None => store::load_app(&state.db, &entry).await?.into(),
    };
    let names = &data.ids.charge_names;
    let plans = build_plans(&config, &compiled, names);
    let mut events = vec![0u32; names.len()];
    for e in data.events.iter() {
        if let Some(n) = events.get_mut(usize::from(e.charge)) {
            *n += 1;
        }
    }
    let mut charges: Vec<PreviewCharge> = names
        .iter()
        .zip(&plans.charge_plan)
        .zip(events)
        .map(|((charge, &plan), events)| {
            let plan = usize::from(plan);
            let matched = if charge.one_time {
                plans.packs.get(plan).map(|p| p.name.clone())
            } else {
                plans.subs.get(plan).map(|p| {
                    let cycle = match p.cycle {
                        Cycle::Monthly => "Monthly",
                        Cycle::Yearly => "Yearly",
                    };
                    format!("{} · {cycle}", p.name)
                })
            };
            PreviewCharge {
                name: charge.name.clone(),
                one_time: charge.one_time,
                events,
                matched,
            }
        })
        .collect();
    charges.sort_by(|a, b| {
        (a.matched.is_some(), std::cmp::Reverse(a.events), &a.name).cmp(&(
            b.matched.is_some(),
            std::cmp::Reverse(b.events),
            &b.name,
        ))
    });
    Ok(Preview {
        unmatched: charges.iter().filter(|c| c.matched.is_none()).count(),
        charges,
        excluded: compute_excluded(&compiled, &data.emails).len(),
        excluded_now: data.excluded.len(),
    })
}

pub async fn save_config(
    state: &AppState,
    code: &str,
    json: Value,
    actor: &str,
) -> Result<i64, ApiError> {
    let (config, compiled) = validate(json).map_err(ApiError::Invalid)?;
    let _guard = state.write.lock().await;
    let mut entry = find(state, code)?;
    let json = serde_json::to_string(&config)?;
    let mut tx = state.db.begin().await?;
    let version = db::apps::add_version(&mut tx, entry.id, &json, actor).await?;
    let detail = format!("{code} v{version}");
    db::audit::log(&mut *tx, actor, "config.save", Some(entry.id), &detail).await?;
    tx.commit().await?;
    (entry.config, entry.compiled, entry.version) = (config, compiled, version);
    apply(state, entry);
    Ok(version)
}

pub async fn rollback(
    state: &AppState,
    code: &str,
    version: i64,
    actor: &str,
) -> Result<(), ApiError> {
    let _guard = state.write.lock().await;
    let mut entry = find(state, code)?;
    let json = db::apps::config_of(&state.db, entry.id, version)
        .await?
        .ok_or(ApiError::NotFound)?;
    let (config, compiled) =
        validate(serde_json::from_str(&json)?).map_err(ApiError::Invalid)?;
    let mut tx = state.db.begin().await?;
    db::apps::activate_version(&mut tx, entry.id, version).await?;
    let detail = format!("{code} v{version}");
    db::audit::log(&mut *tx, actor, "config.rollback", Some(entry.id), &detail).await?;
    tx.commit().await?;
    (entry.config, entry.compiled, entry.version) = (config, compiled, version);
    apply(state, entry);
    Ok(())
}

/// Puts a changed config into use. Events stay as they are.
fn apply(state: &AppState, entry: AppEntry) {
    store::apply_config(state, &entry);
    add_to_registry(state, entry);
    state.wake.notify_waiters();
}

pub async fn archive(state: &AppState, code: &str, actor: &str) -> Result<(), ApiError> {
    let _guard = state.write.lock().await;
    let mut entry = find(state, code)?;
    if entry.active {
        set_status(state, &entry, "archived", "app.archive", actor).await?;
        entry.active = false;
        add_to_registry(state, entry);
        store::remove_app(state, code);
        state.wake.notify_waiters();
    }
    Ok(())
}

pub async fn restore(state: &AppState, code: &str, actor: &str) -> Result<(), ApiError> {
    let _guard = state.write.lock().await;
    let mut entry = find(state, code)?;
    if !entry.active {
        set_status(state, &entry, "active", "app.restore", actor).await?;
        entry.active = true;
        store::add_app(state, &entry).await?;
        let id = entry.id;
        add_to_registry(state, entry);
        let _ = state.start_app.send(id);
    }
    Ok(())
}

async fn set_status(
    state: &AppState,
    entry: &AppEntry,
    status: &str,
    action: &str,
    actor: &str,
) -> Result<(), ApiError> {
    let mut tx = state.db.begin().await?;
    db::apps::set_status(&mut *tx, entry.id, status).await?;
    db::audit::log(&mut *tx, actor, action, Some(entry.id), &entry.code).await?;
    tx.commit().await?;
    Ok(())
}

/// Deletes an archived app and all of its data. There is no way back.
pub async fn delete(
    state: &AppState,
    code: &str,
    confirm_code: &str,
    actor: &str,
) -> Result<(), ApiError> {
    let _guard = state.write.lock().await;
    let entry = find(state, code)?;
    if entry.active {
        return Err(ApiError::Conflict("Archive the app first."));
    }
    if confirm_code != code {
        return Err(ApiError::field(
            "confirm_code",
            "This does not match the app code.",
        ));
    }
    let mut tx = state.db.begin().await?;
    db::apps::delete(&mut *tx, entry.id).await?;
    db::audit::log(&mut *tx, actor, "app.delete", Some(entry.id), code).await?;
    tx.commit().await?;
    state.apps.write().unwrap().apps.remove(code);
    state.secrets.forget(entry.id);
    state.progress.write().unwrap().remove(&entry.id);
    Ok(())
}

/// Tests a key, then saves it for this app.
pub async fn set_key(
    state: &AppState,
    code: &str,
    kind: SecretKind,
    value: &str,
    actor: &str,
) -> Result<(), ApiError> {
    let entry = find(state, code)?;
    secrets::check(state, &entry.config, kind, value)
        .await
        .map_err(|message| ApiError::field(kind.as_str(), message))?;
    let _guard = state.write.lock().await;
    // The app may have been deleted while the key was being tested.
    let entry = find(state, code)?;
    let mut tx = state.db.begin().await?;
    state.secrets.save(&mut *tx, entry.id, kind, value).await?;
    let detail = format!("{code} {}", kind.as_str());
    db::audit::log(&mut *tx, actor, "key.set", Some(entry.id), &detail).await?;
    tx.commit().await?;
    state.secrets.remember(entry.id, kind, value);
    state.wake.notify_waiters();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn config() -> Value {
        json!({
            "name": "Barcode", "partner_id": "1", "partner_app_id": "2",
            "store_info_base_url": "https://sbm.example.com/",
            "pricing": {
                "subscriptions": [
                    {"code": "free", "name": "Free", "regex_pattern": "free", "price": 0, "currency": "USD"},
                    {"code": "pro", "name": "Pro", "regex_pattern": "pro", "price": 27.99, "currency": "USD"}
                ],
                "one_times": [
                    {"code": "pack5k", "name": "5000", "regex_pattern": "\\b5000", "price": 1, "currency": "USD"},
                    {"code": "pack15k", "name": "15000", "regex_pattern": "\\b15000", "price": 2, "currency": "USD"}
                ]
            },
            "excluding": {"excluding_field": "Shop email", "excluding_pattern": "magestore"}
        })
    }

    fn name(name: &str, one_time: bool) -> ChargeName {
        ChargeName { name: name.into(), one_time }
    }

    fn fields(json: Value) -> Vec<String> {
        validate(json).unwrap_err().into_iter().map(|e| e.field).collect()
    }

    #[test]
    fn matches_names_ignoring_case_by_default() {
        let (config, compiled) = validate(config()).unwrap();
        assert_eq!(config.store_info_base_url, "https://sbm.example.com");
        assert_eq!(config.pricing.yearly_regex_pattern, "Year");
        let names = [
            name("PRO_2", false),
            name("Pro (yearly)", false),
            name("free", false),
            name("15000 labels", true),
            name("mystery", false),
        ];
        let (table, unmatched) = map_charges(&compiled, &names);
        assert_eq!(table, [2, 3, 0, 1, NO_PLAN]);
        assert_eq!(unmatched, [name("mystery", false)]);
        let emails = [(1, "a@MAGESTORE.com".to_string()), (2, "b@shop.com".to_string())];
        assert_eq!(compute_excluded(&compiled, &emails).into_iter().collect::<Vec<_>>(), [1]);
    }

    #[test]
    fn case_sensitive_config() {
        let mut json = config();
        json["case_sensitive_regex"] = json!(true);
        let (_, compiled) = validate(json).unwrap();
        assert_eq!(map_charges(&compiled, &[name("PRO", false)]).0, [NO_PLAN]);
    }

    #[test]
    fn errors_name_the_field() {
        let mut json = config();
        json["partner_app_id"] = json!("gid://partners/App/2");
        json["store_info_base_url"] = json!("https://x.com/api/partner/store-info");
        json["pricing"]["subscriptions"][1]["regex_pattern"] = json!("pro(");
        json["pricing"]["one_times"][1]["code"] = json!("pack5k");
        assert_eq!(
            fields(json.clone()),
            [
                "partner_app_id",
                "store_info_base_url",
                "pricing.subscriptions[1].regex_pattern",
                "pricing.one_times[1].code"
            ]
        );
        let errors = validate(json).unwrap_err();
        assert_eq!(errors[2].message, "Invalid regex: unclosed group.");
        assert_eq!(fields(json!({})), [""]);
    }

    #[test]
    fn empty_excluding_pattern_excludes_nobody() {
        let mut json = config();
        json["excluding"]["excluding_pattern"] = json!("");
        let (_, compiled) = validate(json).unwrap();
        assert!(compute_excluded(&compiled, &[(1, "a@b.c".into())]).is_empty());
    }

    #[test]
    fn review_handles() {
        // A config from before this group is still valid.
        assert_eq!(validate(config()).unwrap().0.reviews, Reviews::default());

        let mut json = config();
        json["reviews"] = json!({
            "app_store_handle": " https://apps.shopify.com/my-app/reviews?page=2 ",
            "competitors": [{"handle": "other-app"}, {"handle": "https://apps.shopify.com/third-1#x"}]
        });
        let reviews = validate(json.clone()).unwrap().0.reviews;
        assert_eq!(reviews.app_store_handle, "my-app");
        assert_eq!(reviews.competitors[1].handle, "third-1");

        json["reviews"]["competitors"] =
            json!([{"handle": "my-app"}, {"handle": "Other"}, {"handle": ""}, {"handle": "ok"}]);
        assert_eq!(
            fields(json),
            [0, 1, 2].map(|i| format!("reviews.competitors[{i}].handle"))
        );
    }

    #[test]
    fn bad_review_reasons() {
        let mut json = config();
        json["reviews"] = json!({"bad_reasons": [
            {"code": "bug", "name": " Bug ", "regex_pattern": "crash"},
            {"name": "Price", "regex_pattern": "refund"}
        ]});
        let (config, compiled) = validate(json.clone()).unwrap();
        let reasons = config.reviews.bad_reasons;
        assert_eq!((reasons[0].code.as_str(), reasons[0].name.as_str()), ("bug", "Bug"));
        assert!(reasons[1].code.starts_with("r_"));
        // Follows `case_sensitive_regex`, like every other pattern.
        assert!(compiled.bad_reasons[1].is_match("I want a REFUND"));

        json["reviews"]["bad_reasons"] = json!([
            {"code": "bug", "name": "Bug", "regex_pattern": "crash("},
            {"code": "bug", "name": "Other bug", "regex_pattern": ""},
            {"name": "", "regex_pattern": "x"}
        ]);
        assert_eq!(
            fields(json),
            [
                "reviews.bad_reasons[1].name",
                "reviews.bad_reasons[2].name",
                "reviews.bad_reasons[0].regex_pattern",
                "reviews.bad_reasons[1].regex_pattern",
            ]
        );
    }

    #[test]
    fn seed_files_are_valid() {
        for code in ["sbm", "spop"] {
            let text = std::fs::read_to_string(format!("seed/{code}.json")).unwrap();
            let (config, _) = validate(serde_json::from_str(&text).unwrap()).unwrap();
            assert!(!config.reviews.app_store_handle.is_empty());
            assert_eq!(config.reviews.competitors.len(), 3);
            assert_eq!(config.reviews.bad_reasons.len(), 4);
        }
    }
}
