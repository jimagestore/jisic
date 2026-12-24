//! Calls the real APIs. Run with `cargo test -- --ignored`. Keys come from the
//! environment or `rust/.env`; an app without a key is skipped, not failed.

use anyhow::Result;
use chrono::{TimeDelta, Utc};
use jisic::apps::{AppConfig, validate};
use jisic::auth::Auth;
use jisic::config::Config;
use jisic::secrets::{SecretKind, env_key};
use jisic::settings::General;
use jisic::sources::{SourceError, app_store, partner_api, store_info};
use jisic::{db, state::AppState};

/// (code, config) of every seed file.
fn seeds() -> Result<Vec<(String, AppConfig)>> {
    let mut seeds = Vec::new();
    for file in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/seed"))? {
        let path = file?.path();
        if path.extension().is_none_or(|x| x != "json") {
            continue;
        }
        let code = path.file_stem().unwrap().to_string_lossy().into_owned();
        let json = serde_json::from_str(&std::fs::read_to_string(&path)?)?;
        let (config, _) = validate(json).expect("valid seed config");
        seeds.push((code, config));
    }
    Ok(seeds)
}

/// The key of an app, or `None` with a message when it is not set.
fn key(code: &str, kind: SecretKind) -> Option<String> {
    let _ = dotenvy::dotenv();
    let key = env_key(code, kind);
    if key.is_none() {
        eprintln!("SKIPPED {code}: {} is not set", kind.env_name(code));
    }
    key
}

async fn state(name: &str) -> Result<AppState> {
    let folder = std::env::temp_dir().join(format!("jisic-live-{name}-{}", std::process::id()));
    let config = Config {
        db_path: folder.join("test.db"),
        port: 0,
        seed: None,
    };
    let db = db::open(&config.db_path).await?;
    let auth = Auth::init(&db).await?;
    Ok(AppState::new(db, config, auth)?.0)
}

#[tokio::test]
#[ignore = "calls the real API"]
async fn partner_api_returns_events() -> Result<()> {
    let state = state("events").await?;
    let version = General::default().partner_api_version;
    for (code, config) in seeds()? {
        let Some(token) = key(&code, SecretKind::PartnerToken) else {
            continue;
        };
        let api = partner_api::Client::new(&state, &config, &token, &version);
        api.check().await?;
        let now = Utc::now();
        let (min, max) = (now - TimeDelta::days(30), now);
        let first = api.fetch_events_page(Some(min), max, None).await?;
        assert!(!first.events.is_empty(), "{code}: no event in 30 days");
        for e in &first.events {
            assert!(e.shop.id.starts_with("gid://"), "{code}: shop id {}", e.shop.id);
            assert!(e.shop.name.is_some(), "{code}: shop without a name");
            let is_charge = e.event_type.contains("_CHARGE_");
            assert_eq!(e.charge.is_some(), is_charge, "{code}: {}", e.event_type);
        }
        if let Some(cursor) = &first.next {
            let second = api.fetch_events_page(Some(min), max, Some(cursor)).await?;
            assert_ne!(first.events[0].raw_json, second.events[0].raw_json);
        }
    }
    Ok(())
}

#[tokio::test]
#[ignore = "calls the real API"]
async fn partner_api_rejects_a_wrong_token() -> Result<()> {
    let state = state("token").await?;
    let version = General::default().partner_api_version;
    let (_, config) = seeds()?.remove(0);
    let api = partner_api::Client::new(&state, &config, "prtapi_wrong", &version);
    assert!(matches!(api.check().await, Err(SourceError::Unauthorized(_))));
    Ok(())
}

#[tokio::test]
#[ignore = "calls the real API"]
async fn store_info_answers_for_every_shop() -> Result<()> {
    let state = state("shops").await?;
    let version = General::default().partner_api_version;
    for (code, config) in seeds()? {
        let (Some(token), Some(secret)) = (
            key(&code, SecretKind::PartnerToken),
            key(&code, SecretKind::StoreInfoSecret),
        ) else {
            continue;
        };
        let now = Utc::now();
        let page = partner_api::Client::new(&state, &config, &token, &version)
            .fetch_events_page(Some(now - TimeDelta::days(30)), now, None)
            .await?;
        let mut domains: Vec<String> = page
            .events
            .iter()
            .map(|e| e.shop.myshopify_domain.clone())
            .collect();
        domains.sort();
        domains.dedup();
        domains.truncate(5);
        let answers = store_info::Client::new(&state, &config, &secret)
            .fetch_bulk(&domains)
            .await?;
        assert_eq!(answers.len(), domains.len(), "{code}");
        for a in &answers {
            assert!(a.email.is_some() || a.error.is_some(), "{code}: empty answer");
        }
    }
    Ok(())
}

#[tokio::test]
#[ignore = "calls the real App Store"]
async fn app_store_pages_can_be_read() -> Result<()> {
    let state = state("reviews").await?;
    for (code, config) in seeds()? {
        let handle = &config.reviews.app_store_handle;
        let page = app_store::fetch_page(&state, handle, 1).await?.expect("the app exists");
        assert_eq!(page.header.stars.iter().sum::<u32>(), page.header.total, "{code}");
        assert_eq!(page.reviews.len(), 10, "{code}");
        assert!(page.reviews.iter().all(|r| !r.shop_name.is_empty() && !r.country.is_empty()));
        let after_last = page.header.total.div_ceil(10) + 1;
        let empty = app_store::fetch_page(&state, handle, after_last).await?.unwrap();
        assert!(empty.reviews.is_empty(), "{code}");
    }
    assert_eq!(app_store::fetch_page(&state, "no-app-has-this-handle", 1).await?, None);
    Ok(())
}
