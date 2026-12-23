//! The two keys of each app: DB first, then environment variables (for tests).

use std::collections::HashMap;
use std::sync::RwLock;

use anyhow::Result;
use serde::Serialize;
use sqlx::SqlitePool;

use crate::apps::AppConfig;
use crate::db;
use crate::settings;
use crate::sources::{SourceError, partner_api, store_info};
use crate::state::AppState;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SecretKind {
    PartnerToken,
    StoreInfoSecret,
}

impl SecretKind {
    pub const ALL: [Self; 2] = [Self::PartnerToken, Self::StoreInfoSecret];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::PartnerToken => "partner_token",
            Self::StoreInfoSecret => "store_info_secret",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.as_str() == s)
    }

    pub fn env_name(self, code: &str) -> String {
        format!("{}_{code}", self.as_str()).to_uppercase()
    }
}

#[derive(Debug, Clone)]
struct Saved {
    value: String,
    last4: String,
    updated_at: String,
}

#[derive(Debug, Serialize)]
pub struct SecretInfo {
    pub kind: SecretKind,
    /// `db`, `env` or `missing`.
    pub source: &'static str,
    pub last4: Option<String>,
    pub updated_at: Option<String>,
    pub env_name: String,
}

#[derive(Default)]
pub struct Secrets(RwLock<HashMap<(i64, SecretKind), Saved>>);

/// Reads `PARTNER_TOKEN_<CODE>` / `STORE_INFO_SECRET_<CODE>`. Names are not
/// case-sensitive. An empty value counts as missing.
pub fn env_key(code: &str, kind: SecretKind) -> Option<String> {
    let wanted = kind.env_name(code);
    std::env::vars_os().find_map(|(name, value)| {
        let value = value.to_str()?.trim();
        (name.to_str()?.to_uppercase() == wanted && !value.is_empty()).then(|| value.to_owned())
    })
}

/// Last 4 characters, or nothing when the key is too short to reveal any of it.
fn last4(value: &str) -> String {
    let chars: Vec<char> = value.chars().collect();
    if chars.len() < 12 {
        return String::new();
    }
    chars[chars.len() - 4..].iter().collect()
}

impl Secrets {
    pub async fn load(&self, db: &SqlitePool) -> Result<()> {
        let rows = db::secrets::all(db).await?;
        *self.0.write().unwrap() = rows
            .into_iter()
            .filter_map(|r| {
                let kind = SecretKind::parse(&r.kind)?;
                let saved = Saved {
                    value: r.value,
                    last4: r.last4,
                    updated_at: r.updated_at,
                };
                Some(((r.app_id, kind), saved))
            })
            .collect();
        Ok(())
    }

    pub fn get(&self, app_id: i64, code: &str, kind: SecretKind) -> Option<String> {
        let saved = self.0.read().unwrap().get(&(app_id, kind)).cloned();
        saved.map(|s| s.value).or_else(|| env_key(code, kind))
    }

    /// Never contains the key itself.
    pub fn list(&self, app_id: i64, code: &str) -> Vec<SecretInfo> {
        let saved = self.0.read().unwrap();
        SecretKind::ALL
            .into_iter()
            .map(|kind| {
                let (source, last4, updated_at) = match saved.get(&(app_id, kind)) {
                    Some(s) => ("db", Some(s.last4.clone()), Some(s.updated_at.clone())),
                    None => match env_key(code, kind) {
                        Some(value) => ("env", Some(last4(&value)), None),
                        None => ("missing", None, None),
                    },
                };
                SecretInfo {
                    kind,
                    source,
                    last4,
                    updated_at,
                    env_name: kind.env_name(code),
                }
            })
            .collect()
    }

    pub fn missing(&self, app_id: i64, code: &str) -> Vec<SecretKind> {
        SecretKind::ALL
            .into_iter()
            .filter(|&kind| self.get(app_id, code, kind).is_none())
            .collect()
    }

    pub fn forget(&self, app_id: i64) {
        self.0.write().unwrap().retain(|(id, _), _| *id != app_id);
    }

    /// Writes a key that was already checked. Call `remember` after the commit.
    pub async fn save(
        &self,
        db: impl sqlx::SqliteExecutor<'_>,
        app_id: i64,
        kind: SecretKind,
        value: &str,
    ) -> Result<()> {
        db::secrets::set(db, app_id, kind.as_str(), value, &last4(value), &db::now()).await?;
        Ok(())
    }

    pub fn remember(&self, app_id: i64, kind: SecretKind, value: &str) {
        let saved = Saved {
            value: value.to_owned(),
            last4: last4(value),
            updated_at: db::now(),
        };
        self.0.write().unwrap().insert((app_id, kind), saved);
    }
}

/// Tries a key against its API. The error is a message for the user: one line,
/// then the raw answer of the API if there is one.
pub async fn check(
    state: &AppState,
    config: &AppConfig,
    kind: SecretKind,
    value: &str,
) -> std::result::Result<(), String> {
    if value.is_empty() {
        return Err("Enter a key.".into());
    }
    if !value.chars().all(|c| c.is_ascii_graphic()) {
        return Err("The key contains spaces or invalid characters.".into());
    }
    let result = match kind {
        SecretKind::PartnerToken => {
            let version = settings::load(&state.db)
                .await
                .map_err(|_| "Cannot read settings.".to_string())?
                .partner_api_version;
            partner_api::Client::new(state, config, value, &version)
                .check()
                .await
        }
        SecretKind::StoreInfoSecret => store_info::Client::new(state, config, value).check().await,
    };
    result.map_err(|e| {
        let message = match &e {
            SourceError::Unauthorized(_) => "The API rejected this key.".into(),
            other => format!("Could not test the key: {other}"),
        };
        match e.raw() {
            Some(raw) => format!("{message}\n{raw}"),
            None => message,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn env_names_ignore_case_and_empty_values() {
        // Names are unique to this test, so parallel tests do not see them.
        unsafe {
            std::env::set_var("partner_token_envtest", "abc");
            std::env::set_var("STORE_INFO_SECRET_ENVTEST", "");
        }
        assert_eq!(env_key("envtest", SecretKind::PartnerToken).as_deref(), Some("abc"));
        assert_eq!(env_key("envtest", SecretKind::StoreInfoSecret), None);
    }

    #[test]
    fn last4_hides_short_keys() {
        assert_eq!(last4("prtapi_0123456789abcd"), "abcd");
        assert_eq!(last4("short"), "");
    }
}
