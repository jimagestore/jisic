use sqlx::{FromRow, Result, SqliteConnection, SqlitePool};

use crate::sources::partner_api::ApiEvent;

/// The columns needed to build events in RAM.
#[derive(Debug, FromRow)]
pub struct EventRow {
    pub id: i64,
    #[sqlx(rename = "type")]
    pub event_type: String,
    #[sqlx(rename = "occurredAt")]
    pub occurred_at: String,
    pub shop_id: String,
    #[sqlx(rename = "shop_myshopifyDomain")]
    pub domain: String,
    pub charge_id: String,
    pub charge_name: Option<String>,
    pub charge_test: Option<bool>,
}

const COLUMNS: &str = "id, type, occurredAt, shop_id, shop_myshopifyDomain, charge_id, \
                       charge_name, charge_test";
// The API returns newest first, so within the same second a higher id is older.
const ORDER: &str = "ORDER BY occurredAt, id DESC";

/// Inserts raw events, skipping rows that already exist. Returns how many are new.
pub async fn insert(tx: &mut SqliteConnection, app_id: i64, events: &[ApiEvent]) -> Result<u64> {
    let mut added = 0;
    for e in events {
        let charge = e.charge.as_ref();
        let amount = charge.and_then(|c| c.amount.as_ref());
        added += sqlx::query(
            "INSERT INTO events (app_id, type, occurredAt, shop_id, shop_myshopifyDomain,
                 shop_name, charge_id, charge_name, charge_amount_amount, charge_amount_currencyCode,
                 charge_test, raw_json)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT (app_id, shop_id, type, occurredAt, charge_id) DO NOTHING",
        )
        .bind(app_id)
        .bind(&e.event_type)
        .bind(&e.occurred_at)
        .bind(&e.shop.id)
        .bind(&e.shop.myshopify_domain)
        .bind(&e.shop.name)
        .bind(charge.map_or("", |c| c.id.as_str()))
        .bind(charge.map(|c| c.name.as_str()))
        .bind(amount.map(|a| a.amount.as_str()))
        .bind(amount.map(|a| a.currency_code.as_str()))
        .bind(charge.map(|c| c.test))
        .bind(&e.raw_json)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    }
    Ok(added)
}

pub async fn all(db: &SqlitePool, app_id: i64) -> Result<Vec<EventRow>> {
    sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM events WHERE app_id = ? {ORDER}"
    ))
    .bind(app_id)
    .fetch_all(db)
    .await
}

pub async fn after(db: &SqlitePool, app_id: i64, last_id: i64) -> Result<Vec<EventRow>> {
    sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM events WHERE app_id = ? AND id > ? {ORDER}"
    ))
    .bind(app_id)
    .bind(last_id)
    .fetch_all(db)
    .await
}

pub async fn of_shops(db: &SqlitePool, app_id: i64, shop_ids: &[&str]) -> Result<Vec<EventRow>> {
    let ids = serde_json::to_string(shop_ids).unwrap_or_default();
    sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM events
         WHERE app_id = ? AND shop_id IN (SELECT value FROM json_each(?)) {ORDER}"
    ))
    .bind(app_id)
    .bind(ids)
    .fetch_all(db)
    .await
}
