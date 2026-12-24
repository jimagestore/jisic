//! Sign-in and everything on the Settings page.

use axum::extract::{Path, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{AppendHeaders, IntoResponse};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::ApiError;
use super::meta::{WarningCounts, count_warnings};
use super::reviews::bad_reviews;
use crate::apps::{self, AppConfig};
use crate::auth::{self, ClientIp, Scope, SettingsSession};
use crate::db;
use crate::db::apps::VersionRow;
use crate::secrets::{SecretInfo, SecretKind};
use crate::settings::{self, General, PASSWORD_HASH, REPORT_PASSWORD_HASH};
use crate::sources::app_store::{self, Header};
use crate::state::AppState;

type Done = Result<StatusCode, ApiError>;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/settings/status", get(status))
        .route("/api/settings/setup", post(setup))
        .route("/api/settings/login", post(login))
        .route("/api/settings/logout", post(logout))
        .route("/api/settings/password", put(change_password))
        .route("/api/settings/report-password", put(set_report_password))
        .route("/api/settings/general", get(get_general).put(put_general))
        .route("/api/settings/apps", get(list_apps).post(create_app))
        .route("/api/settings/apps/{code}", get(get_app).delete(delete_app))
        .route("/api/settings/apps/{code}/preview", post(preview))
        .route("/api/settings/apps/{code}/config", put(save_config))
        .route("/api/settings/apps/{code}/rollback/{version}", post(rollback))
        .route("/api/settings/apps/{code}/secrets", get(list_secrets))
        .route("/api/settings/apps/{code}/secrets/{kind}", put(set_secret))
        .route("/api/settings/apps/{code}/archive", post(archive))
        .route("/api/settings/apps/{code}/restore", post(restore))
        .route("/api/settings/apps/{code}/bad-reviews", get(list_bad_reviews))
        .route("/api/settings/apps/{code}/reviews/{review_id}/reasons", put(set_reasons))
        .route("/api/settings/app-store/{handle}", get(app_store_listing))
}

// ---- Sign-in ----

#[derive(Serialize)]
struct Status {
    has_password: bool,
    has_report_password: bool,
    /// Whether the current session opens each page.
    report: bool,
    settings: bool,
}

async fn status(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Status>, ApiError> {
    let scope = auth::token_of(&headers).and_then(|t| state.auth.session(t, false));
    Ok(Json(Status {
        has_password: has_password(&state, PASSWORD_HASH).await?,
        has_report_password: has_password(&state, REPORT_PASSWORD_HASH).await?,
        report: scope.is_some(),
        settings: scope == Some(Scope::Settings),
    }))
}

async fn has_password(state: &AppState, key: &str) -> Result<bool, ApiError> {
    Ok(db::settings::get(&state.db, key).await?.is_some())
}

fn signed_in(state: &AppState, headers: &HeaderMap, scope: Scope) -> impl IntoResponse + use<> {
    if let Some(old) = auth::token_of(headers) {
        state.auth.end_session(old);
    }
    let cookie = auth::session_cookie(&state.auth.create_session(scope));
    (
        StatusCode::NO_CONTENT,
        AppendHeaders([(header::SET_COOKIE, cookie)]),
    )
}

/// Fails when this IP must wait, and counts the attempt otherwise.
fn count_attempt(state: &AppState, ip: &str) -> Result<(), ApiError> {
    if let Some(seconds) = state.auth.blocked_for(ip) {
        return Err(ApiError::TooManyAttempts(seconds));
    }
    state.auth.count_attempt(ip);
    Ok(())
}

#[derive(Deserialize)]
struct SetupBody {
    setup_code: String,
    password: String,
}

async fn setup(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Json(body): Json<SetupBody>,
) -> Result<impl IntoResponse, ApiError> {
    if has_password(&state, PASSWORD_HASH).await? {
        return Err(ApiError::Conflict("Setup is already done."));
    }
    auth::check_new_password("password", &body.password)?;
    count_attempt(&state, &ip)?;
    if !state.auth.check_setup_code(&body.setup_code) {
        return Err(ApiError::field("setup_code", "Incorrect setup code."));
    }
    let hash = auth::hash_password(body.password).await?;
    let _guard = state.write.lock().await;
    if has_password(&state, PASSWORD_HASH).await? {
        return Err(ApiError::Conflict("Setup is already done."));
    }
    db::settings::set(&state.db, PASSWORD_HASH, &hash).await?;
    state.auth.clear_setup_code();
    state.auth.clear_attempts(&ip);
    db::audit::log(&state.db, &ip, "password.setup", None, "").await?;
    Ok(signed_in(&state, &headers, Scope::Settings))
}

#[derive(Deserialize)]
struct LoginBody {
    scope: Scope,
    password: String,
}

async fn login(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Json(body): Json<LoginBody>,
) -> Result<impl IntoResponse, ApiError> {
    count_attempt(&state, &ip)?;
    let scope = auth::check_password(&state.db, body.scope, &body.password)
        .await?
        .ok_or_else(|| ApiError::field("password", "Incorrect password."))?;
    state.auth.clear_attempts(&ip);
    Ok(signed_in(&state, &headers, scope))
}

async fn logout(State(state): State<AppState>, headers: HeaderMap) -> impl IntoResponse {
    if let Some(token) = auth::token_of(&headers) {
        state.auth.end_session(token);
    }
    let cookie = HeaderValue::from_str(&auth::expired_cookie()).unwrap();
    (StatusCode::NO_CONTENT, [(header::SET_COOKIE, cookie)])
}

#[derive(Deserialize)]
struct ChangePasswordBody {
    old: String,
    new: String,
}

async fn change_password(
    _: SettingsSession,
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Json(body): Json<ChangePasswordBody>,
) -> Done {
    auth::check_new_password("new", &body.new)?;
    count_attempt(&state, &ip)?;
    if auth::check_password(&state.db, Scope::Settings, &body.old).await?.is_none() {
        return Err(ApiError::field("old", "Incorrect password."));
    }
    state.auth.clear_attempts(&ip);
    let hash = auth::hash_password(body.new).await?;
    db::settings::set(&state.db, PASSWORD_HASH, &hash).await?;
    db::audit::log(&state.db, &ip, "password.change", None, "settings").await?;
    state.auth.end_others(Scope::Settings, auth::token_of(&headers));
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct ReportPasswordBody {
    password: String,
}

async fn set_report_password(
    _: SettingsSession,
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    Json(body): Json<ReportPasswordBody>,
) -> Done {
    auth::check_new_password("password", &body.password)?;
    let hash = auth::hash_password(body.password).await?;
    db::settings::set(&state.db, REPORT_PASSWORD_HASH, &hash).await?;
    db::audit::log(&state.db, &ip, "password.change", None, "report").await?;
    state.auth.end_others(Scope::Report, None);
    Ok(StatusCode::NO_CONTENT)
}

// ---- General ----

async fn get_general(
    _: SettingsSession,
    State(state): State<AppState>,
) -> Result<Json<General>, ApiError> {
    Ok(Json(settings::load(&state.db).await?))
}

async fn put_general(
    _: SettingsSession,
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    Json(general): Json<General>,
) -> Done {
    let errors = general.validate();
    if !errors.is_empty() {
        return Err(ApiError::Invalid(errors));
    }
    settings::save(&state.db, &general).await?;
    let detail = serde_json::to_string(&general)?;
    db::audit::log(&state.db, &ip, "settings.save", None, &detail).await?;
    state.wake.notify_waiters();
    Ok(StatusCode::NO_CONTENT)
}

// ---- Apps ----

#[derive(Serialize)]
struct AppRow {
    code: String,
    name: String,
    icon_url: String,
    status: &'static str,
    config_version: i64,
    secrets: Vec<SecretInfo>,
    synced_at: Option<String>,
    sync_error: Option<String>,
    warning_counts: WarningCounts,
}

fn status_name(active: bool) -> &'static str {
    if active { "active" } else { "archived" }
}

async fn list_apps(
    _: SettingsSession,
    State(state): State<AppState>,
) -> Result<Json<Vec<AppRow>>, ApiError> {
    let apps: Vec<_> = {
        let registry = state.apps.read().unwrap();
        registry.sorted().into_iter().cloned().collect()
    };
    let mut rows = Vec::new();
    for a in apps {
        rows.push(AppRow {
            status: status_name(a.active),
            config_version: a.version,
            secrets: state.secrets.list(a.id, &a.code),
            synced_at: db::sync_state::get(&state.db, a.id).await?.head_at,
            sync_error: state.progress(a.id).events.error.filter(|_| a.active),
            warning_counts: count_warnings(&state, a.id, &a.code),
            name: a.config.name,
            icon_url: a.config.icon_url,
            code: a.code,
        });
    }
    Ok(Json(rows))
}

#[derive(Default, Deserialize)]
struct Keys {
    #[serde(default)]
    partner_token: String,
    #[serde(default)]
    store_info_secret: String,
}

#[derive(Deserialize)]
struct CreateBody {
    code: String,
    config: Value,
    #[serde(default)]
    keys: Keys,
}

async fn create_app(
    _: SettingsSession,
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    Json(body): Json<CreateBody>,
) -> Result<impl IntoResponse, ApiError> {
    let keys: Vec<(SecretKind, String)> = [
        (SecretKind::PartnerToken, body.keys.partner_token),
        (SecretKind::StoreInfoSecret, body.keys.store_info_secret),
    ]
    .into_iter()
    .map(|(kind, value)| (kind, value.trim().to_owned()))
    .filter(|(_, value)| !value.is_empty())
    .collect();
    let app = apps::create(&state, &body.code, body.config, &keys, &ip).await?;
    Ok((StatusCode::CREATED, Json(json!({ "code": app.code }))))
}

#[derive(Serialize)]
struct AppDetail {
    code: String,
    status: &'static str,
    config_version: i64,
    config: AppConfig,
    versions: Vec<VersionRow>,
}

async fn get_app(
    _: SettingsSession,
    State(state): State<AppState>,
    Path(code): Path<String>,
) -> Result<Json<AppDetail>, ApiError> {
    let app = apps::find(&state, &code)?;
    Ok(Json(AppDetail {
        versions: db::apps::versions(&state.db, app.id).await?,
        status: status_name(app.active),
        config_version: app.version,
        config: app.config,
        code,
    }))
}

async fn preview(
    _: SettingsSession,
    State(state): State<AppState>,
    Path(code): Path<String>,
    Json(config): Json<Value>,
) -> Result<Json<apps::Preview>, ApiError> {
    Ok(Json(apps::preview(&state, &code, config).await?))
}

async fn save_config(
    _: SettingsSession,
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    Path(code): Path<String>,
    Json(config): Json<Value>,
) -> Result<Json<Value>, ApiError> {
    let version = apps::save_config(&state, &code, config, &ip).await?;
    Ok(Json(json!({ "version": version })))
}

async fn rollback(
    _: SettingsSession,
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    Path((code, version)): Path<(String, i64)>,
) -> Done {
    apps::rollback(&state, &code, version, &ip).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn list_secrets(
    _: SettingsSession,
    State(state): State<AppState>,
    Path(code): Path<String>,
) -> Result<Json<Vec<SecretInfo>>, ApiError> {
    let app = apps::find(&state, &code)?;
    Ok(Json(state.secrets.list(app.id, &code)))
}

#[derive(Deserialize)]
struct SecretBody {
    value: String,
}

async fn set_secret(
    _: SettingsSession,
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    Path((code, kind)): Path<(String, String)>,
    Json(body): Json<SecretBody>,
) -> Done {
    let kind = SecretKind::parse(&kind).ok_or(ApiError::NotFound)?;
    apps::set_key(&state, &code, kind, body.value.trim(), &ip).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn archive(
    _: SettingsSession,
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    Path(code): Path<String>,
) -> Done {
    apps::archive(&state, &code, &ip).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn restore(
    _: SettingsSession,
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    Path(code): Path<String>,
) -> Done {
    apps::restore(&state, &code, &ip).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The App Store app of a handle, to see that the right one was typed.
async fn app_store_listing(
    _: SettingsSession,
    State(state): State<AppState>,
    Path(handle): Path<String>,
) -> Result<Json<Header>, ApiError> {
    if !apps::valid_handle(&handle) {
        return Err(ApiError::NotFound);
    }
    match app_store::fetch_page(&state, &handle, 1).await {
        Ok(page) => Ok(Json(page.ok_or(ApiError::NotFound)?.header)),
        Err(e) => {
            tracing::warn!("App Store page of {handle}: {e}");
            Err(ApiError::Upstream(format!("Cannot check this handle: {e}.")))
        }
    }
}

#[derive(Serialize)]
struct BadReviewRow {
    review_id: i64,
    stars: u8,
    shop_name: String,
    posted: NaiveDate,
    body: String,
    /// Codes of the reasons in use.
    reasons: Vec<String>,
    /// Picked by hand, not guessed.
    picked: bool,
}

/// Reviews of our own app with 3 stars or less, newest first.
async fn list_bad_reviews(
    _: SettingsSession,
    State(state): State<AppState>,
    Path(code): Path<String>,
) -> Result<Json<Vec<BadReviewRow>>, ApiError> {
    let app = apps::find(&state, &code)?;
    let reasons = &app.config.reviews.bad_reasons;
    let rows = bad_reviews(&state, &app)
        .await?
        .into_iter()
        .map(|b| BadReviewRow {
            reasons: b.reasons.iter().map(|&i| reasons[i].code.clone()).collect(),
            picked: b.picked,
            posted: b.posted,
            review_id: b.row.review_id,
            stars: b.row.stars,
            shop_name: b.row.shop_name,
            body: b.row.body,
        })
        .collect();
    Ok(Json(rows))
}

#[derive(Deserialize)]
struct ReasonsBody {
    /// Null: guess again.
    reasons: Option<Vec<String>>,
}

/// Saved at once. It is not a part of the config versions.
async fn set_reasons(
    _: SettingsSession,
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    Path((code, review_id)): Path<(String, i64)>,
    Json(body): Json<ReasonsBody>,
) -> Done {
    let app = apps::find(&state, &code)?;
    let config = &app.config.reviews;
    if let Some(reasons) = &body.reasons
        && !reasons.iter().all(|code| config.bad_reasons.iter().any(|r| r.code == *code))
    {
        return Err(ApiError::field("reasons", "One of these reasons does not exist."));
    }
    let json = body.reasons.map(|r| serde_json::to_string(&r)).transpose()?;
    let handle = &config.app_store_handle;
    let mut tx = state.db.begin().await?;
    if !db::reviews::set_reasons(&mut *tx, app.id, handle, review_id, json.as_deref()).await? {
        return Err(ApiError::NotFound);
    }
    let detail = format!("{code} {review_id} {}", json.as_deref().unwrap_or("auto"));
    db::audit::log(&mut *tx, &ip, "review.reasons", Some(app.id), &detail).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct DeleteBody {
    confirm_code: String,
}

async fn delete_app(
    _: SettingsSession,
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    Path(code): Path<String>,
    Json(body): Json<DeleteBody>,
) -> Done {
    apps::delete(&state, &code, &body.confirm_code, &ip).await?;
    Ok(StatusCode::NO_CONTENT)
}
