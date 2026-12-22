use sqlx::{FromRow, Result, SqliteConnection, SqlitePool};

use crate::sources::store_info::StoreInfo;

#[derive(Debug, Clone, FromRow)]
pub struct PendingShop {
    pub shop_id: String,
    pub domain: String,
}

/// Shops that still have the app and have no store-info yet, newest install first.
/// A shop that failed with `UnexpectedError` is tried again once its last try is
/// older than `retry_before`.
pub async fn pending(
    db: &SqlitePool,
    app_id: i64,
    retry_before: &str,
) -> Result<Vec<PendingShop>> {
    // SQLite takes bare columns from the row that holds MAX().
    sqlx::query_as(
        "SELECT e.shop_id, e.domain FROM (
             SELECT shop_id, shop_myshopifyDomain AS domain, type, MAX(occurredAt) AS last_at
             FROM events
             WHERE app_id = ?1 AND type IN ('RELATIONSHIP_INSTALLED', 'RELATIONSHIP_UNINSTALLED')
             GROUP BY shop_id
         ) e
         LEFT JOIN shops s ON s.app_id = ?1 AND s.shop_id = e.shop_id
         WHERE e.type = 'RELATIONSHIP_INSTALLED'
           AND (s.shop_id IS NULL OR (s.error = 'UnexpectedError' AND s.fetched_at < ?2))
         ORDER BY e.last_at DESC",
    )
    .bind(app_id)
    .bind(retry_before)
    .fetch_all(db)
    .await
}

pub async fn save(
    tx: &mut SqliteConnection,
    app_id: i64,
    shop_id: &str,
    info: &StoreInfo,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO shops (app_id, shop_id, shop_domain, email, error, raw_json, fetched_at)
         VALUES (?, ?, ?, ?, ?, ?, ?)
         ON CONFLICT (app_id, shop_id) DO UPDATE SET
             shop_domain = excluded.shop_domain, email = excluded.email,
             error = excluded.error, raw_json = excluded.raw_json,
             fetched_at = excluded.fetched_at",
    )
    .bind(app_id)
    .bind(shop_id)
    .bind(&info.shop_domain)
    .bind(&info.email)
    .bind(&info.error)
    .bind(&info.raw_json)
    .bind(super::now())
    .execute(tx)
    .await?;
    Ok(())
}

/// (shop_id, email) of every shop with a known email.
pub async fn emails(db: &SqlitePool, app_id: i64) -> Result<Vec<(String, String)>> {
    sqlx::query_as("SELECT shop_id, email FROM shops WHERE app_id = ? AND email IS NOT NULL")
        .bind(app_id)
        .fetch_all(db)
        .await
}

/// (shop_id, domain, error) of shops that store-info does not know.
pub async fn not_found(db: &SqlitePool, app_id: i64) -> Result<Vec<(String, String, String)>> {
    sqlx::query_as(
        "SELECT shop_id, COALESCE(shop_domain, shop_id), error FROM shops
         WHERE app_id = ? AND error IN ('store_not_found', 'invalid_domain')
         ORDER BY fetched_at DESC",
    )
    .bind(app_id)
    .fetch_all(db)
    .await
}

pub async fn last_fetch(db: &SqlitePool, app_id: i64) -> Result<Option<String>> {
    sqlx::query_scalar("SELECT MAX(fetched_at) FROM shops WHERE app_id = ?")
        .bind(app_id)
        .fetch_one(db)
        .await
}
