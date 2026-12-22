//! General settings stored in the DB. A missing row means the default.

use anyhow::Result;
use regex::Regex;
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

use crate::apps::FieldError;
use crate::db;

pub const PASSWORD_HASH: &str = "password_hash";
pub const REPORT_PASSWORD_HASH: &str = "report_password_hash";
const SYNC_INTERVAL: &str = "sync_interval_minutes";
const API_VERSION: &str = "partner_api_version";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct General {
    pub sync_interval_minutes: u32,
    pub partner_api_version: String,
}

impl Default for General {
    fn default() -> Self {
        Self {
            sync_interval_minutes: 30,
            partner_api_version: "2026-10".into(),
        }
    }
}

impl General {
    pub fn validate(&self) -> Vec<FieldError> {
        let mut errors = Vec::new();
        if !(5..=1440).contains(&self.sync_interval_minutes) {
            errors.push(FieldError::new(
                "sync_interval_minutes",
                "Must be from 5 to 1440 minutes.",
            ));
        }
        // The version goes into the request URL.
        let version = Regex::new(r"^(\d{4}-(01|04|07|10)|unstable)$").unwrap();
        if !version.is_match(&self.partner_api_version) {
            errors.push(FieldError::new(
                "partner_api_version",
                "Must look like 2026-10 (month 01, 04, 07 or 10).",
            ));
        }
        errors
    }
}

pub async fn load(db: &SqlitePool) -> Result<General> {
    let default = General::default();
    Ok(General {
        sync_interval_minutes: db::settings::get(db, SYNC_INTERVAL)
            .await?
            .and_then(|v| v.parse().ok())
            .unwrap_or(default.sync_interval_minutes),
        partner_api_version: db::settings::get(db, API_VERSION)
            .await?
            .unwrap_or(default.partner_api_version),
    })
}

pub async fn save(db: &SqlitePool, general: &General) -> Result<()> {
    db::settings::set(db, SYNC_INTERVAL, &general.sync_interval_minutes.to_string()).await?;
    db::settings::set(db, API_VERSION, &general.partner_api_version).await?;
    Ok(())
}
