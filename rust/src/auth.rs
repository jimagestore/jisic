//! Report and Settings passwords, first-time setup code and sessions.

use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use anyhow::{Result, anyhow};
use argon2::Argon2;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use axum::extract::{ConnectInfo, FromRequestParts};
use axum::http::HeaderMap;
use axum::http::request::Parts;
use rand::Rng;
use sqlx::SqlitePool;

use crate::api::ApiError;
use crate::db;
use crate::settings::{PASSWORD_HASH, REPORT_PASSWORD_HASH};
use crate::state::AppState;

pub const SESSION_TTL: Duration = Duration::from_secs(30 * 60);
pub const MIN_PASSWORD_LEN: usize = 6;
const MAX_FAILURES: usize = 5;
const FAILURE_WINDOW: Duration = Duration::from_secs(60);
const COOKIE: &str = "jisic_session";
/// Sent by automatic refreshes, which must not keep a session alive.
const BACKGROUND_HEADER: &str = "x-jisic-background";

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Scope {
    Report,
    Settings,
}

struct Session {
    scope: Scope,
    last_seen: Instant,
}

#[derive(Default)]
pub struct Auth {
    /// Only set while there is no Settings password.
    setup_code: Mutex<Option<String>>,
    sessions: Mutex<HashMap<String, Session>>,
    failures: Mutex<HashMap<String, Vec<Instant>>>,
}

impl Auth {
    /// Creates a setup code when no password exists yet, and prints it to the log.
    pub async fn init(db: &SqlitePool) -> Result<Self> {
        let auth = Self::default();
        if db::settings::get(db, PASSWORD_HASH).await?.is_none() {
            let code = new_setup_code();
            tracing::warn!("No Settings password yet. Open Settings and enter setup code: {code}");
            *auth.setup_code.lock().unwrap() = Some(code);
        }
        Ok(auth)
    }

    pub fn check_setup_code(&self, code: &str) -> bool {
        let clean = |s: &str| -> String {
            s.chars()
                .filter(char::is_ascii_alphanumeric)
                .map(|c| c.to_ascii_uppercase())
                .collect()
        };
        let expected = self.setup_code.lock().unwrap();
        expected.as_ref().is_some_and(|e| clean(e) == clean(code))
    }

    pub fn clear_setup_code(&self) {
        *self.setup_code.lock().unwrap() = None;
    }

    pub fn create_session(&self, scope: Scope) -> String {
        let token = hex::encode(rand::rng().random::<[u8; 32]>());
        let mut sessions = self.sessions.lock().unwrap();
        sessions.retain(|_, s| s.last_seen.elapsed() < SESSION_TTL);
        sessions.insert(
            token.clone(),
            Session {
                scope,
                last_seen: Instant::now(),
            },
        );
        token
    }

    /// Scope of a live session. `touch` restarts its idle timer.
    pub fn session(&self, token: &str, touch: bool) -> Option<Scope> {
        let mut sessions = self.sessions.lock().unwrap();
        let session = sessions.get_mut(token)?;
        if session.last_seen.elapsed() >= SESSION_TTL {
            sessions.remove(token);
            return None;
        }
        if touch {
            session.last_seen = Instant::now();
        }
        Some(session.scope)
    }

    pub fn end_session(&self, token: &str) {
        self.sessions.lock().unwrap().remove(token);
    }

    /// Signs out everyone in `scope`, except the session `keep`.
    pub fn end_others(&self, scope: Scope, keep: Option<&str>) {
        self.sessions
            .lock()
            .unwrap()
            .retain(|token, s| s.scope != scope || Some(token.as_str()) == keep);
    }

    /// Seconds to wait when this IP failed too often.
    pub fn blocked_for(&self, ip: &str) -> Option<u64> {
        let mut failures = self.failures.lock().unwrap();
        failures.retain(|_, times| {
            times.retain(|t| t.elapsed() < FAILURE_WINDOW);
            !times.is_empty()
        });
        let times = failures.get(ip).filter(|t| t.len() >= MAX_FAILURES)?;
        let oldest = times[times.len() - MAX_FAILURES];
        Some((FAILURE_WINDOW.saturating_sub(oldest.elapsed())).as_secs() + 1)
    }

    /// Counts an attempt before it is checked, so parallel guesses cannot slip by.
    pub fn count_attempt(&self, ip: &str) {
        let mut failures = self.failures.lock().unwrap();
        failures.entry(ip.to_owned()).or_default().push(Instant::now());
    }

    pub fn clear_attempts(&self, ip: &str) {
        self.failures.lock().unwrap().remove(ip);
    }
}

/// 12 characters without look-alikes, about 59 bits.
fn new_setup_code() -> String {
    const ALPHABET: &[u8] = b"23456789ABCDEFGHJKMNPQRSTUVWXYZ";
    let mut rng = rand::rng();
    let mut code = String::new();
    for i in 0..12 {
        if i > 0 && i % 4 == 0 {
            code.push('-');
        }
        code.push(char::from(ALPHABET[rng.random_range(0..ALPHABET.len())]));
    }
    code
}

/// Argon2 is slow on purpose, so it runs outside the async threads.
pub async fn hash_password(password: String) -> Result<String> {
    tokio::task::spawn_blocking(move || {
        let salt = SaltString::encode_b64(&rand::rng().random::<[u8; 16]>())
            .map_err(|e| anyhow!("salt: {e}"))?;
        Argon2::default()
            .hash_password(password.as_bytes(), &salt)
            .map(|h| h.to_string())
            .map_err(|e| anyhow!("hash: {e}"))
    })
    .await?
}

async fn verify(hash: Option<String>, password: &str) -> Result<bool> {
    let Some(hash) = hash else { return Ok(false) };
    let password = password.to_owned();
    Ok(tokio::task::spawn_blocking(move || {
        PasswordHash::new(&hash).is_ok_and(|h| {
            Argon2::default()
                .verify_password(password.as_bytes(), &h)
                .is_ok()
        })
    })
    .await?)
}

/// Scope of the session this password opens, if it is right. The Settings
/// password also opens reports.
pub async fn check_password(db: &SqlitePool, scope: Scope, password: &str) -> Result<Option<Scope>> {
    if scope == Scope::Report
        && verify(db::settings::get(db, REPORT_PASSWORD_HASH).await?, password).await?
    {
        return Ok(Some(Scope::Report));
    }
    let ok = verify(db::settings::get(db, PASSWORD_HASH).await?, password).await?;
    Ok(ok.then_some(Scope::Settings))
}

pub fn check_new_password(field: &str, password: &str) -> Result<(), ApiError> {
    if password.chars().count() < MIN_PASSWORD_LEN {
        return Err(ApiError::field(field, "At least 6 characters."));
    }
    Ok(())
}

pub fn session_cookie(token: &str) -> String {
    // No Max-Age: the server decides when a session ends.
    format!("{COOKIE}={token}; Path=/; HttpOnly; Secure; SameSite=Strict")
}

pub fn expired_cookie() -> String {
    format!("{COOKIE}=; Path=/; Max-Age=0; HttpOnly; Secure; SameSite=Strict")
}

pub fn token_of(headers: &HeaderMap) -> Option<&str> {
    headers
        .get_all("cookie")
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .find_map(|c| c.trim().strip_prefix(COOKIE)?.strip_prefix('='))
}

/// Real IP of the user. Behind a tunnel the connection comes from this machine,
/// so the proxy headers are used, but only then: other callers could forge them.
/// The last `X-Forwarded-For` entry is the one the tunnel itself added.
pub fn client_ip(headers: &HeaderMap, peer: IpAddr) -> String {
    if !peer.is_loopback() {
        return peer.to_string();
    }
    let get = |name: &str| {
        headers
            .get_all(name)
            .iter()
            .filter_map(|v| v.to_str().ok())
            .next_back()
    };
    get("x-forwarded-for")
        .and_then(|v| v.rsplit(',').next())
        .or_else(|| get("cf-connecting-ip"))
        .and_then(|v| v.trim().parse::<IpAddr>().ok())
        .unwrap_or(peer)
        .to_string()
}

/// IP of the user, for the audit log and login limits.
pub struct ClientIp(pub String);

impl FromRequestParts<AppState> for ClientIp {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, _: &AppState) -> Result<Self, ApiError> {
        let peer = parts
            .extensions
            .get::<ConnectInfo<SocketAddr>>()
            .map_or(IpAddr::from([127, 0, 0, 1]), |c| c.0.ip());
        Ok(Self(client_ip(&parts.headers, peer)))
    }
}

/// Returns the scope of the session, which can be wider than the needed one.
fn require(parts: &Parts, state: &AppState, scope: Scope) -> Result<Scope, ApiError> {
    let touch = !parts.headers.contains_key(BACKGROUND_HEADER);
    let found = token_of(&parts.headers).and_then(|t| state.auth.session(t, touch));
    match found {
        Some(found) if found == Scope::Settings || found == scope => Ok(found),
        _ => Err(ApiError::Unauthorized),
    }
}

/// Extractor: any signed-in user.
pub struct ReportSession(Scope);

impl ReportSession {
    /// Whether the user signed in with the Settings password.
    pub fn is_settings(&self) -> bool {
        self.0 == Scope::Settings
    }
}

impl FromRequestParts<AppState> for ReportSession {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, ApiError> {
        require(parts, state, Scope::Report).map(Self)
    }
}

/// Extractor: a user signed in with the Settings password.
pub struct SettingsSession;

impl FromRequestParts<AppState> for SettingsSession {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, ApiError> {
        require(parts, state, Scope::Settings).map(|_| Self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_after_five_attempts() {
        let auth = Auth::default();
        for _ in 0..4 {
            auth.count_attempt("1.1.1.1");
        }
        assert_eq!(auth.blocked_for("1.1.1.1"), None);
        auth.count_attempt("1.1.1.1");
        assert!(auth.blocked_for("1.1.1.1").is_some_and(|s| s <= 61));
        assert_eq!(auth.blocked_for("2.2.2.2"), None);
        auth.clear_attempts("1.1.1.1");
        assert_eq!(auth.blocked_for("1.1.1.1"), None);
    }

    #[test]
    fn proxy_headers_only_count_from_this_machine() {
        let mut h = HeaderMap::new();
        h.insert("x-forwarded-for", "9.9.9.9, 5.6.7.8".parse().unwrap());
        let local = IpAddr::from([127, 0, 0, 1]);
        let remote = IpAddr::from([10, 0, 0, 7]);
        assert_eq!(client_ip(&h, local), "5.6.7.8");
        assert_eq!(client_ip(&h, remote), "10.0.0.7");
        assert_eq!(client_ip(&HeaderMap::new(), local), "127.0.0.1");
    }

    #[test]
    fn sessions_end_on_request() {
        let auth = Auth::default();
        let a = auth.create_session(Scope::Settings);
        let b = auth.create_session(Scope::Settings);
        let r = auth.create_session(Scope::Report);
        auth.end_others(Scope::Settings, Some(&a));
        assert_eq!(auth.session(&a, true), Some(Scope::Settings));
        assert_eq!(auth.session(&b, true), None);
        assert_eq!(auth.session(&r, true), Some(Scope::Report));
        auth.end_session(&a);
        assert_eq!(auth.session(&a, true), None);
    }

    #[test]
    fn setup_code_ignores_case_and_dashes() {
        let auth = Auth::default();
        assert!(!auth.check_setup_code(""));
        *auth.setup_code.lock().unwrap() = Some("K7QP-2M9X-W4TD".into());
        assert!(auth.check_setup_code("k7qp2m9xw4td"));
        assert!(!auth.check_setup_code("K7QP"));
    }
}
