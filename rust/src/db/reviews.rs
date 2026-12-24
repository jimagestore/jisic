use sqlx::{FromRow, Result, SqliteConnection, SqliteExecutor, SqlitePool};

use crate::reviews::{Edit, Known, RawReply, RawReview};
use crate::sources::app_store::Header;

/// One read of the top of a review page.
#[derive(Debug, Clone, FromRow)]
pub struct CrawlRow {
    pub handle: String,
    pub at: String,
    pub app_name: String,
    pub rating_text: String,
    pub total: u32,
    pub list_note: Option<String>,
}

/// The latest crawl of every handle, also of handles no longer in the config.
pub async fn latest_crawls(db: &SqlitePool, app_id: i64) -> Result<Vec<CrawlRow>> {
    // SQLite takes bare columns from the row that holds MAX().
    sqlx::query_as(
        "SELECT handle, MAX(at) AS at, app_name, rating_text, total, list_note
         FROM store_crawls WHERE app_id = ? GROUP BY handle",
    )
    .bind(app_id)
    .fetch_all(db)
    .await
}

/// Times of the last crawls of a handle that gave a complete list.
#[derive(Debug, Clone, Default, FromRow)]
pub struct LastReads {
    pub complete: Option<String>,
    /// The last one that read every page.
    pub full: Option<String>,
}

pub async fn last_reads(db: &SqlitePool, app_id: i64, handle: &str) -> Result<LastReads> {
    sqlx::query_as(
        "SELECT MAX(at) AS complete, MAX(CASE WHEN full_read = 1 THEN at END) AS full
         FROM store_crawls WHERE app_id = ? AND handle = ? AND list_ok = 1",
    )
    .bind(app_id)
    .bind(handle)
    .fetch_one(db)
    .await
}

#[derive(Debug, Clone, FromRow)]
pub struct ReviewRow {
    pub review_id: i64,
    pub stars: u8,
    pub first_date_text: String,
    pub date_text: String,
    pub shop_name: String,
    pub country: String,
    pub usage_text: String,
    pub body: String,
    pub reply_id: Option<i64>,
    pub reply_date_text: Option<String>,
    pub reply_body: Option<String>,
    pub archived_crawl_id: Option<i64>,
    pub reasons_json: Option<String>,
}

const COLUMNS: &str = "review_id, stars, first_date_text, date_text, shop_name, country, \
                       usage_text, body, reply_id, reply_date_text, reply_body, \
                       archived_crawl_id, reasons_json";

impl From<ReviewRow> for Known {
    fn from(row: ReviewRow) -> Self {
        Self {
            archived: row.archived_crawl_id.is_some(),
            review: RawReview {
                id: row.review_id,
                stars: row.stars,
                date_text: row.date_text,
                shop_name: row.shop_name,
                country: row.country,
                usage_text: row.usage_text,
                body: row.body,
                reply: row.reply_id.map(|id| RawReply {
                    id,
                    date_text: row.reply_date_text.unwrap_or_default(),
                    body: row.reply_body.unwrap_or_default(),
                }),
            },
        }
    }
}

/// Every review of a handle, archived ones included.
pub async fn all(db: &SqlitePool, app_id: i64, handle: &str) -> Result<Vec<ReviewRow>> {
    sqlx::query_as(&format!("SELECT {COLUMNS} FROM reviews WHERE app_id = ? AND handle = ?"))
        .bind(app_id)
        .bind(handle)
        .fetch_all(db)
        .await
}

/// Reviews with 3 stars or less that are on the App Store now.
pub async fn bad(db: &SqlitePool, app_id: i64, handle: &str) -> Result<Vec<ReviewRow>> {
    sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM reviews
         WHERE app_id = ? AND handle = ? AND stars <= 3 AND archived_crawl_id IS NULL"
    ))
    .bind(app_id)
    .bind(handle)
    .fetch_all(db)
    .await
}

/// The columns needed to count.
#[derive(Debug, FromRow)]
pub struct CountRow {
    pub handle: String,
    pub review_id: i64,
    pub stars: u8,
    pub first_date_text: String,
    pub first_crawl_id: i64,
}

pub async fn for_counting(db: &SqlitePool, app_id: i64) -> Result<Vec<CountRow>> {
    sqlx::query_as(
        "SELECT handle, review_id, stars, first_date_text, first_crawl_id
         FROM reviews WHERE app_id = ?",
    )
    .bind(app_id)
    .fetch_all(db)
    .await
}

/// (review_id, first date) of the reviews of every app whose first date is known.
pub async fn known_dates(db: &SqlitePool) -> Result<Vec<(i64, String)>> {
    sqlx::query_as(
        "SELECT review_id, first_date_text FROM reviews
         WHERE first_date_text NOT LIKE 'Edited %'",
    )
    .fetch_all(db)
    .await
}

#[derive(Debug, FromRow)]
pub struct ChangeRow {
    pub handle: String,
    pub review_id: i64,
    pub kind: String,
    pub crawl_id: i64,
    /// Time of the crawl.
    pub at: String,
}

/// `archived` and `back` rows found between two times. `to` is excluded.
pub async fn changes(
    db: &SqlitePool,
    app_id: i64,
    from: &str,
    to: &str,
) -> Result<Vec<ChangeRow>> {
    sqlx::query_as(
        "SELECT c.handle, c.review_id, c.kind, c.crawl_id, s.at
         FROM review_changes c JOIN store_crawls s ON s.id = c.crawl_id
         WHERE c.app_id = ? AND c.kind IN ('archived', 'back') AND s.at >= ? AND s.at < ?",
    )
    .bind(app_id)
    .bind(from)
    .bind(to)
    .fetch_all(db)
    .await
}

/// Adds a crawl and returns its id. `list_note` is set when the list is not complete.
pub async fn add_crawl(
    tx: &mut SqliteConnection,
    app_id: i64,
    handle: &str,
    at: &str,
    header: &Header,
    list_note: Option<&str>,
    full_read: bool,
) -> Result<i64> {
    let [s1, s2, s3, s4, s5] = header.stars;
    sqlx::query_scalar(
        "INSERT INTO store_crawls (app_id, handle, at, app_name, rating_text, total,
             stars_1, stars_2, stars_3, stars_4, stars_5, list_ok, list_note, full_read)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
    )
    .bind(app_id)
    .bind(handle)
    .bind(at)
    .bind(&header.name)
    .bind(&header.rating)
    .bind(header.total)
    .bind(s1)
    .bind(s2)
    .bind(s3)
    .bind(s4)
    .bind(s5)
    .bind(list_note.is_none())
    .bind(list_note)
    .bind(full_read)
    .fetch_one(tx)
    .await
}

/// Adds or updates a review that is on the App Store now.
pub async fn save(
    tx: &mut SqliteConnection,
    app_id: i64,
    handle: &str,
    crawl_id: i64,
    review: &RawReview,
) -> Result<()> {
    let reply = review.reply.as_ref();
    sqlx::query(
        "INSERT INTO reviews (app_id, handle, review_id, stars, first_date_text, date_text,
             shop_name, country, usage_text, body, reply_id, first_reply_date_text,
             reply_date_text, reply_body, first_crawl_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?11, ?12, ?13)
         ON CONFLICT (app_id, handle, review_id) DO UPDATE SET
             stars = excluded.stars, date_text = excluded.date_text,
             shop_name = excluded.shop_name, country = excluded.country,
             usage_text = excluded.usage_text, body = excluded.body,
             reply_id = excluded.reply_id, reply_date_text = excluded.reply_date_text,
             first_reply_date_text =
                 COALESCE(first_reply_date_text, excluded.first_reply_date_text),
             reply_body = excluded.reply_body, archived_crawl_id = NULL",
    )
    .bind(app_id)
    .bind(handle)
    .bind(review.id)
    .bind(review.stars)
    .bind(&review.date_text)
    .bind(&review.shop_name)
    .bind(&review.country)
    .bind(&review.usage_text)
    .bind(&review.body)
    .bind(reply.map(|r| r.id))
    .bind(reply.map(|r| &r.date_text))
    .bind(reply.map(|r| &r.body))
    .bind(crawl_id)
    .execute(tx)
    .await?;
    Ok(())
}

pub async fn archive(
    tx: &mut SqliteConnection,
    app_id: i64,
    handle: &str,
    crawl_id: i64,
    review_id: i64,
) -> Result<()> {
    sqlx::query(
        "UPDATE reviews SET archived_crawl_id = ?
         WHERE app_id = ? AND handle = ? AND review_id = ?",
    )
    .bind(crawl_id)
    .bind(app_id)
    .bind(handle)
    .bind(review_id)
    .execute(tx)
    .await?;
    Ok(())
}

pub async fn add_change(
    tx: &mut SqliteConnection,
    app_id: i64,
    handle: &str,
    crawl_id: i64,
    change: &Edit,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO review_changes (app_id, handle, crawl_id, review_id, kind, old_json)
         VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(app_id)
    .bind(handle)
    .bind(crawl_id)
    .bind(change.review_id)
    .bind(change.kind.as_str())
    .bind(change.old.as_ref().map(ToString::to_string))
    .execute(tx)
    .await?;
    Ok(())
}

/// Sets the reasons picked by hand, or `None` to guess again.
/// Returns whether there is such a bad review.
pub async fn set_reasons(
    db: impl SqliteExecutor<'_>,
    app_id: i64,
    handle: &str,
    review_id: i64,
    reasons_json: Option<&str>,
) -> Result<bool> {
    let done = sqlx::query(
        "UPDATE reviews SET reasons_json = ?
         WHERE app_id = ? AND handle = ? AND review_id = ? AND stars <= 3",
    )
    .bind(reasons_json)
    .bind(app_id)
    .bind(handle)
    .bind(review_id)
    .execute(db)
    .await?;
    Ok(done.rows_affected() > 0)
}
