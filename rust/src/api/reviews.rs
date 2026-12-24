//! `GET /api/reviews` and `GET /api/reviews/series`: App Store reviews of an app
//! and its competitors.

use std::collections::HashMap;

use axum::Json;
use axum::extract::{Query, State};
use chrono::{DateTime, Days, NaiveDate};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};

use super::ApiError;
use super::series::{Group, columns_or_error};
use super::stats::{Range, check_days, day_start_utc};
use crate::apps::{self, AppEntry};
use crate::auth::ReportSession;
use crate::db;
use crate::db::reviews::{CrawlRow, ReviewRow};
use crate::reviews::analyze::reasons_of;
use crate::reviews::{
    Change, ChangeKind, Counts, PostedDates, ReasonCount, Review, StarGroup, count,
    count_reasons, new_per_column,
};
use crate::state::AppState;

fn active_app(state: &AppState, code: &str) -> Result<AppEntry, ApiError> {
    let app = apps::find(state, code)?;
    if app.active { Ok(app) } else { Err(ApiError::NotFound) }
}

/// Last crawls of the handles that are in the config now.
pub struct LastCrawls {
    /// Our own app first, then the competitors in config order.
    handles: Vec<(String, Option<CrawlRow>)>,
}

impl LastCrawls {
    /// `None` when the app has no App Store handle.
    pub async fn load(state: &AppState, app: &AppEntry) -> Result<Option<Self>, ApiError> {
        let config = &app.config.reviews;
        if config.app_store_handle.is_empty() {
            return Ok(None);
        }
        let crawls = db::reviews::latest_crawls(&state.db, app.id).await?;
        let mut crawls: HashMap<String, CrawlRow> =
            crawls.into_iter().map(|c| (c.handle.clone(), c)).collect();
        let competitors = config.competitors.iter().map(|c| c.handle.clone());
        let handles = std::iter::once(config.app_store_handle.clone())
            .chain(competitors)
            .map(|handle| {
                let crawl = crawls.remove(&handle);
                (handle, crawl)
            })
            .collect();
        Ok(Some(Self { handles }))
    }

    pub fn own(&self) -> Option<&CrawlRow> {
        self.handles.first()?.1.as_ref()
    }

    /// Time of the latest crawl of any handle. Null until our own reviews were
    /// read once: before that there is nothing to show.
    pub fn crawled_at(&self) -> Option<String> {
        self.own()?;
        self.handles.iter().filter_map(|(_, c)| Some(c.as_ref()?.at.clone())).max()
    }

    /// Why a list is not complete, for every handle where it is not.
    pub fn list_note(&self) -> Option<String> {
        let notes: Vec<String> = self
            .handles
            .iter()
            .enumerate()
            .filter_map(|(i, (_, crawl))| {
                let crawl = crawl.as_ref()?;
                let note = crawl.list_note.as_ref()?;
                Some(if i == 0 { note.clone() } else { format!("{}: {note}", crawl.app_name) })
            })
            .collect();
        (!notes.is_empty()).then(|| notes.join("; "))
    }

    /// (handle, name, own) of every app of the report.
    fn apps<'a>(&'a self, app: &'a AppEntry) -> impl Iterator<Item = (&'a str, &'a str, bool)> {
        self.handles.iter().enumerate().map(|(i, (handle, crawl))| {
            let name = match crawl {
                _ if i == 0 => &app.config.name,
                Some(crawl) => &crawl.app_name,
                None => handle,
            };
            (handle.as_str(), name.as_str(), i == 0)
        })
    }
}

/// Reviews of every handle, ready to count.
async fn load_reviews(state: &AppState, app_id: i64) -> Result<HashMap<String, Vec<Review>>, ApiError> {
    let rows = db::reviews::for_counting(&state.db, app_id).await?;
    let dates = posted_dates(state, rows.iter().map(|r| r.first_date_text.as_str())).await?;
    let mut reviews: HashMap<String, Vec<Review>> = HashMap::new();
    for row in rows {
        let Some(posted) = dates.posted(row.review_id, &row.first_date_text) else {
            tracing::warn!("Review {} has an unknown date", row.review_id);
            continue;
        };
        reviews.entry(row.handle).or_default().push(Review {
            id: row.review_id,
            stars: row.stars,
            posted: posted.day,
            first_crawl_id: row.first_crawl_id,
        });
    }
    Ok(reviews)
}

/// The dates of other reviews are only needed to estimate a hidden one.
async fn posted_dates<'a>(
    state: &AppState,
    mut texts: impl Iterator<Item = &'a str>,
) -> Result<PostedDates, ApiError> {
    if !texts.any(|t| t.starts_with("Edited ")) {
        return Ok(PostedDates::default());
    }
    let known = db::reviews::known_dates(&state.db).await?;
    Ok(PostedDates::new(known.iter().map(|(id, text)| (*id, text.as_str()))))
}

#[derive(Serialize)]
struct AppCounts {
    handle: String,
    name: String,
    own: bool,
    current: Counts,
    prev: Counts,
}

#[derive(Serialize)]
struct GroupCounts {
    stars: &'static str,
    apps: Vec<AppCounts>,
}

#[derive(Serialize)]
struct Unreplied {
    stars: u8,
    shop_name: String,
    country: String,
    usage_text: String,
    posted: NaiveDate,
    posted_estimated: bool,
    body: String,
}

/// Only for viewers with the Settings password.
#[derive(Serialize)]
struct Bad {
    /// Longest waiting first.
    unreplied: Vec<Unreplied>,
    reasons: Vec<ReasonCount>,
    bad_total: usize,
}

#[derive(Default, Serialize)]
pub struct Answer {
    crawled_at: Option<String>,
    list_note: Option<String>,
    rating: Option<String>,
    total: Option<u32>,
    groups: Vec<GroupCounts>,
    bad: Option<Bad>,
}

pub async fn get(
    session: ReportSession,
    State(state): State<AppState>,
    Query(range): Query<Range>,
) -> Result<Json<Answer>, ApiError> {
    let tz = range.check()?;
    let app = active_app(&state, &range.app)?;
    let Some(crawls) = LastCrawls::load(&state, &app).await? else {
        return Ok(Json(Answer::default()));
    };
    let reviews = load_reviews(&state, app.id).await?;
    let days = Days::new((range.to - range.from).num_days().unsigned_abs() + 1);
    let prev = (range.from - days, range.from - Days::new(1));
    let changes = load_changes(&state, app.id, (prev.0, range.to), tz).await?;

    let mut groups: Vec<GroupCounts> = StarGroup::ALL
        .map(|g| GroupCounts { stars: g.label(), apps: Vec::new() })
        .into();
    for (handle, name, own) in crawls.apps(&app) {
        let reviews = reviews.get(handle).map_or(&[][..], Vec::as_slice);
        let changes = changes.get(handle).map_or(&[][..], Vec::as_slice);
        let current = count(reviews, changes, (range.from, range.to));
        let prev = count(reviews, changes, prev);
        for (i, group) in groups.iter_mut().enumerate() {
            group.apps.push(AppCounts {
                handle: handle.to_owned(),
                name: name.to_owned(),
                own,
                current: current[i],
                prev: prev[i],
            });
        }
    }
    let bad = if session.is_settings() { Some(load_bad(&state, &app).await?) } else { None };
    Ok(Json(Answer {
        crawled_at: crawls.crawled_at(),
        list_note: crawls.list_note(),
        rating: crawls.own().map(|c| c.rating_text.clone()),
        total: crawls.own().map(|c| c.total),
        groups,
        bad,
    }))
}

/// `archived` and `back` rows by handle. Crawls belong to a day of the viewer.
async fn load_changes(
    state: &AppState,
    app_id: i64,
    (from, to): (NaiveDate, NaiveDate),
    tz: Tz,
) -> Result<HashMap<String, Vec<Change>>, ApiError> {
    let from = db::to_text(day_start_utc(from, tz));
    let to = db::to_text(day_start_utc(to + Days::new(1), tz));
    let mut changes: HashMap<String, Vec<Change>> = HashMap::new();
    for row in db::reviews::changes(&state.db, app_id, &from, &to).await? {
        let at = DateTime::parse_from_rfc3339(&row.at)?;
        changes.entry(row.handle).or_default().push(Change {
            review_id: row.review_id,
            kind: if row.kind == "back" { ChangeKind::Back } else { ChangeKind::Archived },
            crawl_id: row.crawl_id,
            day: at.with_timezone(&tz).date_naive(),
        });
    }
    Ok(changes)
}

/// A bad review of our own app, with its reasons.
pub struct BadReview {
    pub row: ReviewRow,
    pub posted: NaiveDate,
    pub estimated: bool,
    /// Indexes of `reviews.bad_reasons` in the config.
    pub reasons: Vec<usize>,
    /// The reasons were picked by hand.
    pub picked: bool,
}

/// Newest first.
pub async fn bad_reviews(state: &AppState, app: &AppEntry) -> Result<Vec<BadReview>, ApiError> {
    let config = &app.config.reviews;
    let rows = db::reviews::bad(&state.db, app.id, &config.app_store_handle).await?;
    let dates = posted_dates(state, rows.iter().map(|r| r.first_date_text.as_str())).await?;
    let codes: Vec<&str> = config.bad_reasons.iter().map(|r| r.code.as_str()).collect();
    let mut bad = Vec::new();
    for row in rows {
        let Some(posted) = dates.posted(row.review_id, &row.first_date_text) else {
            continue;
        };
        let picked: Option<Vec<String>> =
            row.reasons_json.as_deref().map(serde_json::from_str).transpose()?;
        bad.push(BadReview {
            posted: posted.day,
            estimated: posted.estimated,
            reasons: reasons_of(&row.body, picked.as_deref(), &codes, &app.compiled.bad_reasons),
            picked: picked.is_some(),
            row,
        });
    }
    bad.sort_by_key(|b| std::cmp::Reverse((b.posted, b.row.review_id)));
    Ok(bad)
}

async fn load_bad(state: &AppState, app: &AppEntry) -> Result<Bad, ApiError> {
    let bad = bad_reviews(state, app).await?;
    let names: Vec<&str> = app.config.reviews.bad_reasons.iter().map(|r| r.name.as_str()).collect();
    let texts: Vec<_> = bad.iter().map(|b| (b.row.body.as_str(), b.reasons.clone())).collect();
    Ok(Bad {
        reasons: count_reasons(&texts, &names, &app.compiled.bad_reasons),
        bad_total: bad.len(),
        unreplied: bad
            .iter()
            .rev()
            .filter(|b| b.row.reply_id.is_none())
            .map(|b| Unreplied {
                stars: b.row.stars,
                shop_name: b.row.shop_name.clone(),
                country: b.row.country.clone(),
                usage_text: b.row.usage_text.clone(),
                posted: b.posted,
                posted_estimated: b.estimated,
                body: b.row.body.clone(),
            })
            .collect(),
    })
}

/// No time zone: a review only has a day.
#[derive(Deserialize)]
pub struct SeriesParams {
    app: String,
    from: NaiveDate,
    to: NaiveDate,
    group: Group,
}

#[derive(Serialize)]
struct SeriesColumn {
    from: NaiveDate,
    to: NaiveDate,
}

#[derive(Serialize)]
struct SeriesApp {
    handle: String,
    name: String,
    own: bool,
    /// New reviews per column.
    new: Vec<u32>,
}

#[derive(Serialize)]
pub struct SeriesAnswer {
    columns: Vec<SeriesColumn>,
    apps: Vec<SeriesApp>,
}

pub async fn get_series(
    _: ReportSession,
    State(state): State<AppState>,
    Query(params): Query<SeriesParams>,
) -> Result<Json<SeriesAnswer>, ApiError> {
    check_days(params.from, params.to)?;
    let starts = columns_or_error(params.from, params.to, params.group)?;
    let app = active_app(&state, &params.app)?;
    let mut apps = Vec::new();
    if let Some(crawls) = LastCrawls::load(&state, &app).await? {
        let reviews = load_reviews(&state, app.id).await?;
        for (handle, name, own) in crawls.apps(&app) {
            let reviews = reviews.get(handle).map_or(&[][..], Vec::as_slice);
            apps.push(SeriesApp {
                handle: handle.to_owned(),
                name: name.to_owned(),
                own,
                new: new_per_column(reviews, &starts),
            });
        }
    }
    let columns = starts
        .windows(2)
        .map(|d| SeriesColumn { from: d[0], to: d[1] - Days::new(1) })
        .collect();
    Ok(Json(SeriesAnswer { columns, apps }))
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use serde_json::{Value, json};
    use tower::ServiceExt;

    use super::*;
    use crate::auth::{Auth, Scope, session_cookie};
    use crate::config::Config;
    use crate::reviews::{RawReply, RawReview};
    use crate::sources::app_store::Header;

    struct Server {
        state: AppState,
        scope: Scope,
    }

    impl Server {
        /// An app with the handle "own" and the competitor "rival".
        async fn new(handle: &str) -> Self {
            let config = Config { db_path: "".into(), port: 0, seed: None };
            let (state, _) =
                AppState::new(db::open_memory().await, config, Auth::default()).unwrap();
            let config = json!({
                "name": "My app", "partner_id": "1", "partner_app_id": "2",
                "store_info_base_url": "https://app.example.com",
                "reviews": {
                    "app_store_handle": handle,
                    "competitors": [{"handle": "rival"}],
                    "bad_reasons": [
                        {"code": "support", "name": "Slow support", "regex_pattern": "answer"},
                        {"code": "bug", "name": "Bug", "regex_pattern": "crash"}
                    ]
                }
            });
            apps::create(&state, "app", config, &[], "test").await.unwrap();
            Self { state, scope: Scope::Settings }
        }

        async fn call(&self, method: &str, path: &str, body: Value) -> (StatusCode, Value) {
            let cookie = session_cookie(&self.state.auth.create_session(self.scope));
            let request = Request::builder()
                .method(method)
                .uri(path)
                .header("cookie", cookie.split(';').next().unwrap())
                .header("accept", "application/json")
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .unwrap();
            let router = crate::api::router(self.state.clone());
            let response = router.oneshot(request).await.unwrap();
            let status = response.status();
            let bytes = axum::body::to_bytes(response.into_body(), usize::MAX).await.unwrap();
            (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
        }

        async fn get(&self, path: &str) -> Value {
            let (status, body) = self.call("GET", path, Value::Null).await;
            assert_eq!(status, StatusCode::OK, "{path}: {body}");
            body
        }

        /// Reviews as (id, stars, day of December 2026, text, has a reply).
        async fn add(&self, handle: &str, list: &[(i64, u8, u32, &str, bool)]) {
            let app = apps::find(&self.state, "app").unwrap();
            let header = Header {
                name: format!("{handle} on the store"),
                rating: "4.9".into(),
                total: list.len() as u32,
                ..Default::default()
            };
            let mut tx = self.state.db.begin().await.unwrap();
            let at = "2026-12-20T20:00:00.000000Z";
            let crawl = db::reviews::add_crawl(&mut tx, app.id, handle, at, &header, None, true)
                .await
                .unwrap();
            for &(id, stars, day, body, replied) in list {
                let review = RawReview {
                    id,
                    stars,
                    date_text: format!("December {day}, 2026"),
                    body: body.into(),
                    reply: replied.then(RawReply::default),
                    ..Default::default()
                };
                db::reviews::save(&mut tx, app.id, handle, crawl, &review).await.unwrap();
            }
            tx.commit().await.unwrap();
        }
    }

    const REPORT: &str = "/api/reviews?app=app&from=2026-12-11&to=2026-12-20&tz=UTC";

    #[tokio::test]
    async fn report_of_all_apps() {
        let server = Server::new("own").await;
        // Nothing was read yet.
        let empty = server.get(REPORT).await;
        assert_eq!((&empty["crawled_at"], &empty["total"]), (&Value::Null, &Value::Null));
        assert_eq!(empty["groups"][0]["apps"][1]["name"], "rival");
        assert_eq!(server.get("/api/meta").await["apps"][0]["reviews"]["crawled_at"], Value::Null);

        let own = [(5, 5, 20, "", false), (4, 5, 11, "", false), (3, 5, 10, "", false)];
        server.add("own", &own).await;
        server.add("rival", &[(9, 3, 12, "", false)]).await;
        let report = server.get(REPORT).await;
        assert_eq!((&report["rating"], &report["total"]), (&json!("4.9"), &json!(3)));
        let labels: Vec<_> =
            report["groups"].as_array().unwrap().iter().map(|g| g["stars"].clone()).collect();
        assert_eq!(labels, ["5", "3-4", "1-2"]);
        let five = &report["groups"][0]["apps"];
        assert_eq!((&five[0]["name"], &five[0]["own"]), (&json!("My app"), &json!(true)));
        assert_eq!(five[0]["current"], json!({"gain": 2, "new": 2, "back": 0, "archived": 0}));
        assert_eq!(five[0]["prev"]["new"], 1);
        let other = &report["groups"][1]["apps"][1];
        assert_eq!((&other["name"], &other["current"]["gain"]), (&json!("rival on the store"), &json!(1)));

        let path = "/api/reviews/series?app=app&from=2026-12-10&to=2026-12-20&group=week";
        let series = server.get(path).await;
        assert_eq!(series["columns"][1], json!({"from": "2026-12-14", "to": "2026-12-20"}));
        assert_eq!(series["apps"][0]["new"], json!([2, 1]));
        assert_eq!(series["apps"][1]["new"], json!([1, 0]));
    }

    #[tokio::test]
    async fn crawls_belong_to_the_day_of_the_viewer() {
        let server = Server::new("own").await;
        server.add("own", &[(1, 5, 1, "", false)]).await;
        sqlx::query(
            "INSERT INTO review_changes (app_id, handle, crawl_id, review_id, kind)
             VALUES (1, 'own', 1, 1, 'archived')",
        )
        .execute(&server.state.db)
        .await
        .unwrap();
        // The crawl ran at 20:00 UTC on the 20th, which is the 21st in Hanoi.
        let archived = async |tz: &str| {
            let report = server.get(&REPORT.replace("UTC", tz)).await;
            report["groups"][0]["apps"][0]["current"]["archived"].clone()
        };
        assert_eq!(archived("UTC").await, 1);
        assert_eq!(archived("Asia/Ho_Chi_Minh").await, 0);
    }

    #[tokio::test]
    async fn bad_reviews_need_the_settings_password() {
        let mut server = Server::new("own").await;
        let bad = [
            (4, 3, 18, "It crashes.", true),
            (3, 1, 12, "No answer.", false),
            (2, 2, 5, "", false),
            (1, 5, 1, "They answer fast.", false),
        ];
        server.add("own", &bad).await;
        let list = server.get(REPORT).await["bad"].clone();
        assert_eq!(list["bad_total"], 3);
        let waiting: Vec<_> =
            list["unreplied"].as_array().unwrap().iter().map(|r| r["posted"].clone()).collect();
        assert_eq!(waiting, ["2026-12-05", "2026-12-12"]);
        let names = |list: &Value| -> Vec<String> {
            let reasons = list["reasons"].as_array().unwrap().iter();
            reasons.map(|r| format!("{} {}", r["name"].as_str().unwrap(), r["count"])).collect()
        };
        assert_eq!(names(&list), ["Slow support 1", "Bug 1", "Other 1"]);

        let path = "/api/settings/apps/app/bad-reviews";
        let rows = server.get(path).await;
        assert_eq!((&rows[0]["review_id"], &rows[0]["reasons"]), (&json!(4), &json!(["bug"])));
        let pick = async |id: i64, reasons: Value| {
            let path = format!("/api/settings/apps/app/reviews/{id}/reasons");
            server.call("PUT", &path, json!({ "reasons": reasons })).await.0
        };
        assert_eq!(pick(4, json!(["support"])).await, StatusCode::NO_CONTENT);
        assert_eq!(pick(3, json!([])).await, StatusCode::NO_CONTENT);
        assert_eq!(pick(3, json!(["nope"])).await, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(pick(99, json!([])).await, StatusCode::NOT_FOUND);
        let list = server.get(REPORT).await["bad"].clone();
        assert_eq!(names(&list), ["Slow support 1", "Other 2"]);
        assert_eq!(server.get(path).await[0]["picked"], true);
        assert_eq!(pick(4, Value::Null).await, StatusCode::NO_CONTENT);
        assert_eq!(server.get(path).await[0]["reasons"], json!(["bug"]));

        assert!(server.get("/api/meta").await["apps"][0]["warning_counts"].is_object());
        server.scope = Scope::Report;
        assert_eq!(server.get(REPORT).await["bad"], Value::Null);
        assert_eq!(server.get("/api/meta").await["apps"][0]["warning_counts"], Value::Null);
        for path in [path, "/api/warnings?app=app"] {
            assert_eq!(server.call("GET", path, Value::Null).await.0, StatusCode::UNAUTHORIZED);
        }
    }

    #[tokio::test]
    async fn refresh_reviews() {
        let server = Server::new("own").await;
        let refresh = "/api/refresh?app=app&source=reviews";
        for _ in 0..2 {
            assert_eq!(server.call("POST", refresh, Value::Null).await.0, StatusCode::ACCEPTED);
        }
        let progress = server.get("/api/progress?app=app").await;
        assert_eq!(progress["reviews"]["state"], "queued");
        assert_eq!(progress["events"]["state"], "idle");
        server.state.update_crawl(1, |s| s.finish(true));
        let (status, body) = server.call("POST", refresh, Value::Null).await;
        assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
        assert!(body["retry_after"].as_u64().unwrap() > 590);
    }

    #[tokio::test]
    async fn an_app_without_a_handle() {
        let server = Server::new("").await;
        let report = server.get(REPORT).await;
        assert_eq!((&report["crawled_at"], &report["groups"]), (&Value::Null, &json!([])));
        assert_eq!(server.get("/api/meta").await["apps"][0]["reviews"], Value::Null);
        let refresh = "/api/refresh?app=app&source=reviews";
        assert_eq!(server.call("POST", refresh, Value::Null).await.0, StatusCode::CONFLICT);
    }
}
