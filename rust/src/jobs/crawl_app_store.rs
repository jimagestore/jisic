//! Reads App Store reviews, one handle at a time for all apps together.
//!
//! Numbers at the top of the page are read first and used to check the list.
//! A list that does not match them is never compared with the reviews we have,
//! or a page that was missed would look like archived reviews.

use std::collections::{BTreeMap, HashMap};
use std::future::Future;
use std::time::Duration;

use anyhow::Result;
use chrono::{DateTime, Datelike, NaiveDate, TimeDelta, Utc};

use crate::apps::AppEntry;
use crate::db;
use crate::db::reviews::LastReads;
use crate::reviews::{ChangeKind, Known, PostedDates, RawReview, compare};
use crate::sources::SourceError;
use crate::sources::app_store::{Header, REVIEWS_PER_PAGE, ReviewPage, fetch_page};
use crate::state::{AppState, SyncState};

/// How often the loop looks for work when nobody wakes it.
const LOOK_AGAIN: Duration = Duration::from_secs(60);
const EVERY: TimeDelta = TimeDelta::hours(24);
/// Handles that are due soon join a crawl that starts now.
const NEARLY: TimeDelta = TimeDelta::hours(20);
const FULL_EVERY: TimeDelta = TimeDelta::days(7);
const RETRY_AFTER: TimeDelta = TimeDelta::hours(1);
const MAX_TRIES: u32 = 3;
/// A pause before the only second try of a page.
const PAGE_RETRY: Duration = Duration::from_secs(5);

/// Failed tries of one handle, or of the whole App Store.
#[derive(Debug, Default, Clone, Copy)]
struct Tries {
    failed: u32,
    /// Not before this time.
    next: Option<DateTime<Utc>>,
}

impl Tries {
    fn may_start(&self, now: DateTime<Utc>) -> bool {
        self.next.is_none_or(|next| next <= now)
    }

    /// After this try, the next one is tomorrow.
    fn on_last(&self) -> bool {
        self.failed + 1 >= MAX_TRIES
    }

    fn fail(&mut self, now: DateTime<Utc>) {
        if self.on_last() {
            (self.failed, self.next) = (0, Some(now + EVERY));
        } else {
            (self.failed, self.next) = (self.failed + 1, Some(now + RETRY_AFTER));
        }
    }
}

/// Kept in RAM only: a restart may try again sooner.
#[derive(Debug, Default)]
struct Memory {
    handles: HashMap<(i64, String), Tries>,
    /// The App Store refused us.
    blocked: Tries,
}

impl Memory {
    fn may_start(&self, app_id: i64, handle: &str, now: DateTime<Utc>) -> bool {
        let tries = self.handles.get(&(app_id, handle.to_owned()));
        tries.is_none_or(|t| t.may_start(now))
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Target {
    handle: String,
    /// Place in the config: 0 is the app itself, competitors follow.
    index: usize,
}

struct Job {
    app: AppEntry,
    targets: Vec<Target>,
    /// Every handle of the app, not only some of them.
    all: bool,
    /// Started by the schedule, not by a person.
    scheduled: bool,
}

pub async fn run(state: AppState) {
    let mut memory = Memory::default();
    if let Err(e) = remember_last_crawls(&state).await {
        tracing::error!("Cannot read the last crawls: {e:#}");
    }
    loop {
        // Registered before looking, so a change made meanwhile is not missed.
        let wake = state.wake.notified();
        tokio::pin!(wake);
        wake.as_mut().enable();
        forget_old_errors(&state);
        match next_job(&state, &memory).await {
            Ok(Some(job)) => {
                crawl(&state, &job, &mut memory).await;
                continue;
            }
            Ok(None) => {}
            Err(e) => tracing::error!("Cannot plan the next crawl: {e:#}"),
        }
        tokio::select! {
            () = tokio::time::sleep(LOOK_AGAIN) => {}
            () = &mut wake => {}
        }
    }
}

/// So that a restart does not allow a refresh right after a crawl.
async fn remember_last_crawls(state: &AppState) -> Result<()> {
    for app in active_apps(state) {
        let own = &app.config.reviews.app_store_handle;
        let crawls = db::reviews::latest_crawls(&state.db, app.id).await?;
        if let Some(last) = crawls.iter().find(|c| c.handle == *own) {
            let at = parse(&last.at)?;
            state.update_crawl(app.id, |s| s.finished(at));
        }
    }
    Ok(())
}

/// The config may have changed since the last crawl.
fn forget_old_errors(state: &AppState) {
    for app in active_apps(state) {
        let handles: Vec<String> = targets(&app).into_iter().map(|t| t.handle).collect();
        let errors = state.progress(app.id).reviews.errors;
        if errors.iter().any(|e| !handles.contains(&e.handle)) {
            state.update_crawl(app.id, |s| s.keep_errors_of(&handles));
        }
    }
}

fn parse(text: &str) -> Result<DateTime<Utc>> {
    Ok(DateTime::parse_from_rfc3339(text)?.to_utc())
}

/// Apps whose reviews are read.
fn active_apps(state: &AppState) -> Vec<AppEntry> {
    let registry = state.apps.read().unwrap();
    let apps = registry.sorted().into_iter().filter(|a| a.active);
    apps.filter(|a| !a.config.reviews.app_store_handle.is_empty()).cloned().collect()
}

fn targets(app: &AppEntry) -> Vec<Target> {
    let reviews = &app.config.reviews;
    let competitors = reviews.competitors.iter().map(|c| &c.handle);
    std::iter::once(&reviews.app_store_handle)
        .chain(competitors)
        .enumerate()
        .map(|(index, handle)| Target {
            handle: handle.clone(),
            index,
        })
        .collect()
}

/// A refresh asked by a person comes first, then handles never read, then the
/// daily crawl.
async fn next_job(state: &AppState, memory: &Memory) -> Result<Option<Job>> {
    let apps = active_apps(state);
    for app in &apps {
        if state.progress(app.id).reviews.state == SyncState::Queued {
            return Ok(Some(Job {
                targets: targets(app),
                app: app.clone(),
                all: true,
                scheduled: false,
            }));
        }
    }
    let now = Utc::now();
    if !memory.blocked.may_start(now) {
        return Ok(None);
    }
    for app in apps {
        let mut last = HashMap::new();
        for crawl in db::reviews::latest_crawls(&state.db, app.id).await? {
            last.insert(crawl.handle, parse(&crawl.at)?);
        }
        let every = targets(&app);
        let due = due_targets(&every, &last, now, |h| memory.may_start(app.id, h, now));
        if !due.is_empty() {
            return Ok(Some(Job {
                all: due.len() == every.len(),
                targets: due,
                app,
                scheduled: true,
            }));
        }
    }
    Ok(None)
}

fn due_targets(
    every: &[Target],
    last: &HashMap<String, DateTime<Utc>>,
    now: DateTime<Utc>,
    may_start: impl Fn(&str) -> bool,
) -> Vec<Target> {
    let pick = |min_age: TimeDelta| -> Vec<Target> {
        let old = |t: &&Target| last.get(&t.handle).is_none_or(|at| now - at >= min_age);
        every.iter().filter(old).filter(|t| may_start(&t.handle)).cloned().collect()
    };
    let due = pick(EVERY);
    // Handles never read do not pull the others along.
    if due.iter().all(|t| !last.contains_key(&t.handle)) { due } else { pick(NEARLY) }
}

/// Our own reviews are always read in full. Competitors are read in full the
/// first time and once a week, each on its own weekday to spread the requests.
fn reads_all(target: &Target, app_id: i64, last: &LastReads, now: DateTime<Utc>, scheduled: bool) -> bool {
    let full = last.full.as_deref().and_then(|at| parse(at).ok());
    let Some(full) = full.filter(|_| target.index > 0) else {
        return true;
    };
    let weekday = (app_id * 3 + target.index as i64).rem_euclid(7);
    let my_day = weekday == i64::from(now.weekday().num_days_from_monday());
    now - full >= FULL_EVERY || (scheduled && my_day && now - full >= NEARLY)
}

async fn crawl(state: &AppState, job: &Job, memory: &mut Memory) {
    let app = &job.app;
    state.update_crawl(app.id, |s| s.start(db::now()));
    for (i, target) in job.targets.iter().enumerate() {
        // The app may have been archived or changed meanwhile.
        let current = active_apps(state).into_iter().find(|a| a.id == app.id);
        if !current.is_some_and(|a| targets(&a).iter().any(|t| t.handle == target.handle)) {
            continue;
        }
        let place = (i + 1, job.targets.len());
        let now = Utc::now();
        let key = (app.id, target.handle.clone());
        let mut tries = memory.handles.get(&key).copied().unwrap_or_default();
        match crawl_handle(state, job, target, place, tries.on_last()).await {
            Ok(()) => {
                memory.handles.remove(&key);
                memory.blocked = Tries::default();
            }
            Err(Failure::Blocked(message)) => {
                tracing::error!("Reviews of {}: {message}, crawl stopped", target.handle);
                memory.blocked.fail(now);
                state.update_crawl(app.id, |s| s.fail_handle(&target.handle, message));
                for other in active_apps(state) {
                    state.update_crawl(other.id, |s| s.block());
                }
                break;
            }
            Err(Failure::Other(message)) => {
                tracing::error!("Reviews of {}: {message}", target.handle);
                tries.fail(now);
                memory.handles.insert(key, tries);
                state.update_crawl(app.id, |s| s.fail_handle(&target.handle, message));
            }
        }
    }
    state.update_crawl(app.id, |s| s.finish(job.all));
}

#[derive(Debug, PartialEq)]
enum Failure {
    /// Stop everything.
    Blocked(String),
    /// Only this handle failed.
    Other(String),
}

impl From<SourceError> for Failure {
    fn from(e: SourceError) -> Self {
        match e {
            SourceError::Blocked(message) => Self::Blocked(message),
            e => Self::Other(e.to_string()),
        }
    }
}

impl From<anyhow::Error> for Failure {
    fn from(e: anyhow::Error) -> Self {
        Self::Other(format!("{e:#}"))
    }
}

async fn crawl_handle(
    state: &AppState,
    job: &Job,
    target: &Target,
    place: (usize, usize),
    last_try: bool,
) -> Result<(), Failure> {
    let (app_id, handle) = (job.app.id, target.handle.as_str());
    let started = Utc::now();
    let last = db::reviews::last_reads(&state.db, app_id, handle).await.map_err(anyhow::Error::from)?;
    let name = if target.index == 0 { &job.app.config.name } else { &target.handle };
    state.update_crawl(app_id, |s| s.enter(handle, name, place));

    let rows = db::reviews::all(&state.db, app_id, handle).await.map_err(anyhow::Error::from)?;
    let known: HashMap<i64, Known> =
        rows.into_iter().map(|row| (row.review_id, row.into())).collect();
    let quick = !reads_all(target, app_id, &last, started, job.scheduled);
    let mut pages = StorePages { state, handle };
    let show = |header: &Header, page, page_total| {
        state.update_crawl(app_id, |s| {
            s.name = Some(header.name.clone());
            (s.page, s.page_total) = (page, page_total);
        });
    };
    let read = read_list(&mut pages, &known, quick, show).await?;
    // Often a review was posted while we read. Only the last try is saved as it is.
    if let Some(note) = &read.note
        && !last_try
    {
        return Err(Failure::Other(format!("the list was not complete, {note}")));
    }
    save(state, app_id, handle, started, &read, &known, &last).await?;
    let kind = if read.full { "all pages" } else { "quick read" };
    let note = read.note.as_deref().unwrap_or("complete");
    tracing::info!("Reviews of {handle}: {} ({kind}, {note})", read.header.total);
    Ok(())
}

/// Where review pages come from. Tests have their own.
trait Pages {
    fn page(&mut self, page: u32) -> impl Future<Output = Result<ReviewPage, Failure>> + Send;
}

struct StorePages<'a> {
    state: &'a AppState,
    handle: &'a str,
}

impl Pages for StorePages<'_> {
    async fn page(&mut self, page: u32) -> Result<ReviewPage, Failure> {
        let mut answer = fetch_page(self.state, self.handle, page).await;
        // One lost connection should not waste hundreds of pages.
        if matches!(answer, Err(SourceError::Refused { .. } | SourceError::Other(_))) {
            tokio::time::sleep(PAGE_RETRY).await;
            answer = fetch_page(self.state, self.handle, page).await;
        }
        answer?.ok_or_else(|| Failure::Other("page not found (404)".into()))
    }
}

#[derive(Debug)]
struct Read {
    header: Header,
    reviews: Vec<RawReview>,
    /// Every page was read.
    full: bool,
    /// Why the list is not complete.
    note: Option<String>,
}

/// Reads the numbers at the top, then the list. A quick read stops at a page
/// without news when the numbers match, and otherwise goes on to the last page.
async fn read_list(
    pages: &mut impl Pages,
    known: &HashMap<i64, Known>,
    mut quick: bool,
    on_page: impl Fn(&Header, u32, Option<u32>),
) -> Result<Read, Failure> {
    let first = pages.page(1).await?;
    let header = first.header;
    if header.stars.iter().sum::<u32>() != header.total {
        return Err(Failure::Other("the star counts do not add up to the total".into()));
    }
    let page_total = header.total.div_ceil(REVIEWS_PER_PAGE).max(1);
    let visible = |id: &i64| known.get(id).is_some_and(|k| !k.archived);
    let mut found: BTreeMap<i64, RawReview> = BTreeMap::new();
    let mut reviews = first.reviews;
    let mut page = 1;
    loop {
        on_page(&header, page, (!quick).then_some(page_total));
        let empty = reviews.is_empty();
        let no_news = reviews.iter().all(|r| visible(&r.id));
        for review in reviews {
            // A review can move to the next page while we read.
            found.entry(review.id).or_insert(review);
        }
        if quick && no_news {
            let rest = known.values().filter(|k| !k.archived && !found.contains_key(&k.review.id));
            let stars = rest.map(|k| k.review.stars).chain(found.values().map(|r| r.stars));
            if count_stars(stars) == header.stars {
                let reviews = found.into_values().collect();
                return Ok(Read { header, reviews, full: false, note: None });
            }
            quick = false;
        }
        // One page more than expected, for a review that moved there.
        if empty || found.len() >= header.total as usize || page > page_total {
            break;
        }
        page += 1;
        reviews = pages.page(page).await?.reviews;
    }
    let note = difference(&header.stars, &count_stars(found.values().map(|r| r.stars)));
    let reviews = found.into_values().collect();
    Ok(Read { header, reviews, full: true, note })
}

fn count_stars(stars: impl Iterator<Item = u8>) -> [u32; 5] {
    let mut counts = [0; 5];
    for star in stars {
        if let Some(n) = usize::from(star).checked_sub(1).and_then(|i| counts.get_mut(i)) {
            *n += 1;
        }
    }
    counts
}

/// For example "4★ count off by 1".
fn difference(expected: &[u32; 5], counted: &[u32; 5]) -> Option<String> {
    let notes: Vec<String> = (0..5)
        .rev()
        .filter(|&i| expected[i] != counted[i])
        .map(|i| format!("{}★ count off by {}", i + 1, expected[i].abs_diff(counted[i])))
        .collect();
    (!notes.is_empty()).then(|| notes.join(", "))
}

/// Writes a crawl in one transaction. An incomplete list only adds the numbers
/// at the top of the page.
async fn save(
    state: &AppState,
    app_id: i64,
    handle: &str,
    at: DateTime<Utc>,
    read: &Read,
    known: &HashMap<i64, Known>,
    last: &LastReads,
) -> Result<()> {
    let dates = db::reviews::known_dates(&state.db).await?;
    let stored = dates.iter().map(|(id, text)| (*id, text.as_str()));
    let fresh = read.reviews.iter().map(|r| (r.id, r.date_text.as_str()));
    let dates = PostedDates::new(stored.chain(fresh));
    let posted = |r: &RawReview| -> NaiveDate {
        dates.posted(r.id, &r.date_text).map_or(at.date_naive(), |p| p.day)
    };
    let previous = match &last.complete {
        Some(text) => Some(parse(text)?.date_naive()),
        None => None,
    };

    let mut tx = state.db.begin().await?;
    let note = read.note.as_deref();
    let time = db::to_text(at);
    let crawl_id =
        db::reviews::add_crawl(&mut tx, app_id, handle, &time, &read.header, note, read.full)
            .await?;
    if note.is_none() {
        let diff = compare(known, &read.reviews, read.full, previous, posted);
        for review in &diff.save {
            db::reviews::save(&mut tx, app_id, handle, crawl_id, review).await?;
        }
        for change in &diff.changes {
            if change.kind == ChangeKind::Archived {
                db::reviews::archive(&mut tx, app_id, handle, crawl_id, change.review_id).await?;
            }
            db::reviews::add_change(&mut tx, app_id, handle, crawl_id, change).await?;
        }
    }
    tx.commit().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::auth::Auth;
    use crate::config::Config;

    const HANDLE: &str = "my-app";

    /// Reviews from (id, stars) pairs, newest first. The day follows the id.
    fn list(reviews: &[(i64, u8)]) -> Vec<RawReview> {
        let day = |id| NaiveDate::from_ymd_opt(2026, 1, 1).unwrap() + TimeDelta::days(id);
        reviews
            .iter()
            .map(|&(id, stars)| RawReview {
                id,
                stars,
                date_text: day(id).format("%B %-d, %Y").to_string(),
                shop_name: format!("Shop {id}"),
                body: "Text".into(),
                ..Default::default()
            })
            .collect()
    }

    /// Reviews with 5 stars and falling ids.
    fn fives(from: i64, count: usize) -> Vec<RawReview> {
        list(&(0..count as i64).map(|i| (from - i, 5)).collect::<Vec<_>>())
    }

    struct FakePages {
        header: Header,
        reviews: Vec<RawReview>,
        asked: Vec<u32>,
        /// This page comes back empty.
        lost: Option<u32>,
    }

    impl FakePages {
        fn new(reviews: Vec<RawReview>) -> Self {
            let header = Header {
                name: "My app".into(),
                rating: "4.9".into(),
                total: reviews.len() as u32,
                stars: count_stars(reviews.iter().map(|r| r.stars)),
            };
            Self { header, reviews, asked: Vec::new(), lost: None }
        }
    }

    impl Pages for FakePages {
        async fn page(&mut self, page: u32) -> Result<ReviewPage, Failure> {
            self.asked.push(page);
            let size = REVIEWS_PER_PAGE as usize;
            let rows = self.reviews.iter().skip((page as usize - 1) * size).take(size);
            let reviews = if self.lost == Some(page) { vec![] } else { rows.cloned().collect() };
            Ok(ReviewPage { header: self.header.clone(), reviews })
        }
    }

    fn known(reviews: &[RawReview]) -> HashMap<i64, Known> {
        let one = |r: &RawReview| (r.id, Known { review: r.clone(), archived: false });
        reviews.iter().map(one).collect()
    }

    async fn read(pages: &mut FakePages, before: &[RawReview], quick: bool) -> Read {
        read_list(pages, &known(before), quick, |_, _, _| {}).await.unwrap()
    }

    #[tokio::test]
    async fn reads_every_page_and_checks_the_list() {
        let mut pages = FakePages::new(fives(125, 25));
        let done = read(&mut pages, &[], false).await;
        assert_eq!((done.reviews.len(), done.full, done.note), (25, true, None));
        assert_eq!(pages.asked, [1, 2, 3]);

        // An empty page ends the list too early.
        pages.lost = Some(2);
        let done = read(&mut pages, &[], false).await;
        assert_eq!(done.note.as_deref(), Some("5★ count off by 15"));

        pages.header.stars[0] = 1;
        let result = read_list(&mut pages, &HashMap::new(), false, |_, _, _| {}).await;
        assert!(matches!(result, Err(Failure::Other(m)) if m.contains("do not add up")));
    }

    #[tokio::test]
    async fn an_app_without_reviews() {
        let mut pages = FakePages::new(vec![]);
        let done = read(&mut pages, &[], false).await;
        assert_eq!((done.reviews.len(), done.note, pages.asked.len()), (0, None, 1));
    }

    #[tokio::test]
    async fn a_quick_read_stops_at_known_reviews() {
        let before = fives(100, 60);
        let mut now = fives(103, 3);
        now.extend(before.clone());
        let mut pages = FakePages::new(now);
        let done = read(&mut pages, &before, true).await;
        assert_eq!((done.full, done.note), (false, None));
        assert_eq!(pages.asked, [1, 2]);
    }

    #[tokio::test]
    async fn a_quick_read_goes_on_when_the_numbers_differ() {
        let before = fives(100, 60);
        // One review is gone from page 4, one has other stars on page 5.
        let mut now = before.clone();
        now.remove(35);
        now[45].stars = 1;
        let mut pages = FakePages::new(now.clone());
        let done = read(&mut pages, &before, true).await;
        assert_eq!((done.full, done.note, done.reviews.len()), (true, None, 59));
        assert_eq!(pages.asked, [1, 2, 3, 4, 5, 6]);
        // The same list as when everything is read from the start.
        let full = read(&mut FakePages::new(now), &before, false).await;
        assert_eq!(full.reviews, done.reviews);
    }

    async fn state() -> (AppState, i64) {
        let config = Config { db_path: "".into(), port: 0, seed: None };
        let db = db::open_memory().await;
        let state = AppState::new(db, config, Auth::default()).unwrap().0;
        let id = db::apps::insert(&state.db, "app", "test").await.unwrap();
        (state, id)
    }

    /// Saves one crawl on a day of December 2026.
    async fn save_on(state: &AppState, app_id: i64, day: u32, reviews: &[RawReview], note: Option<&str>) {
        let rows = db::reviews::all(&state.db, app_id, HANDLE).await.unwrap();
        let known = rows.into_iter().map(|r| (r.review_id, r.into())).collect();
        let last = db::reviews::last_reads(&state.db, app_id, HANDLE).await.unwrap();
        let at = parse(&format!("2026-12-{day:02}T08:00:00Z")).unwrap();
        let read = Read {
            header: FakePages::new(reviews.to_vec()).header,
            reviews: reviews.to_vec(),
            full: true,
            note: note.map(Into::into),
        };
        save(state, app_id, HANDLE, at, &read, &known, &last).await.unwrap();
    }

    /// (crawl, review, kind, old values) of every change.
    async fn changes(state: &AppState) -> Vec<(i64, i64, String, Option<String>)> {
        sqlx::query_as("SELECT crawl_id, review_id, kind, old_json FROM review_changes ORDER BY id")
            .fetch_all(&state.db)
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn a_review_that_changes_goes_away_and_comes_back() {
        let (state, app) = state().await;
        // Id 334 is December 1, 336 is December 3.
        save_on(&state, app, 2, &list(&[(334, 5), (300, 4)]), None).await;
        // The first crawl has nothing to compare with.
        assert_eq!(changes(&state).await, []);

        save_on(&state, app, 3, &list(&[(336, 5), (334, 5), (300, 4)]), None).await;
        assert_eq!(changes(&state).await, []);

        // 300 loses a star.
        save_on(&state, app, 4, &list(&[(336, 5), (334, 5), (300, 3)]), None).await;
        // 300 is gone.
        save_on(&state, app, 5, &list(&[(336, 5), (334, 5)]), None).await;
        // It comes back with other stars and text, and 299 was never seen before.
        let mut now = list(&[(336, 5), (334, 5), (300, 1), (299, 5)]);
        now[2].body = "Worse".into();
        save_on(&state, app, 6, &now, None).await;

        let edited = json!({"stars": 4}).to_string();
        let back = json!({"stars": 3, "body": "Text"}).to_string();
        assert_eq!(
            changes(&state).await,
            [
                (3, 300, "edited".to_owned(), Some(edited)),
                (4, 300, "archived".to_owned(), None),
                (5, 300, "back".to_owned(), Some(back)),
                (5, 299, "back".to_owned(), None),
            ]
        );
        let rows = db::reviews::all(&state.db, app, HANDLE).await.unwrap();
        assert_eq!(rows.len(), 4);
        let row = rows.iter().find(|r| r.review_id == 300).unwrap();
        assert_eq!((row.stars, row.body.as_str(), row.archived_crawl_id), (1, "Worse", None));
    }

    #[tokio::test]
    async fn an_incomplete_list_changes_no_review() {
        let (state, app) = state().await;
        save_on(&state, app, 2, &list(&[(334, 5), (300, 4)]), None).await;
        save_on(&state, app, 3, &list(&[(336, 5)]), Some("4★ count off by 1")).await;
        assert_eq!(changes(&state).await, []);
        assert_eq!(db::reviews::all(&state.db, app, HANDLE).await.unwrap().len(), 2);
        let latest = db::reviews::latest_crawls(&state.db, app).await.unwrap().remove(0);
        assert_eq!(latest.list_note.as_deref(), Some("4★ count off by 1"));
        let last = db::reviews::last_reads(&state.db, app, HANDLE).await.unwrap();
        assert_eq!(last.complete.unwrap(), "2026-12-02T08:00:00.000000Z");
    }

    #[tokio::test]
    async fn a_crawl_keeps_picked_reasons_and_the_first_dates() {
        let (state, app) = state().await;
        let mut reviews = list(&[(334, 1)]);
        save_on(&state, app, 2, &reviews, None).await;
        let picked = Some("[\"bug\"]");
        assert!(db::reviews::set_reasons(&state.db, app, HANDLE, 334, picked).await.unwrap());

        let reply = |day: &str| crate::reviews::RawReply { date_text: day.into(), ..Default::default() };
        reviews[0].date_text = "Edited December 3, 2026".into();
        reviews[0].reply = Some(reply("December 3, 2026"));
        save_on(&state, app, 3, &reviews, None).await;
        reviews[0].reply = Some(reply("Edited December 4, 2026"));
        save_on(&state, app, 4, &reviews, None).await;

        let row = db::reviews::all(&state.db, app, HANDLE).await.unwrap().remove(0);
        assert_eq!(row.reasons_json.as_deref(), picked);
        assert_eq!(row.first_date_text, "December 1, 2026");
        assert_eq!(row.date_text, "Edited December 3, 2026");
        let first: String = sqlx::query_scalar("SELECT first_reply_date_text FROM reviews")
            .fetch_one(&state.db)
            .await
            .unwrap();
        assert_eq!(first, "December 3, 2026");
    }

    #[test]
    fn plans_the_daily_crawl() {
        let now = parse("2026-12-10T08:00:00Z").unwrap();
        let every: Vec<Target> = ["own", "a", "b"]
            .iter()
            .enumerate()
            .map(|(index, h)| Target { handle: (*h).into(), index })
            .collect();
        let hours = |list: &[(&str, i64)]| -> HashMap<String, DateTime<Utc>> {
            list.iter().map(|(h, age)| ((*h).to_owned(), now - TimeDelta::hours(*age))).collect()
        };
        let due = |last: &[(&str, i64)], resting: &str| -> Vec<String> {
            let due = due_targets(&every, &hours(last), now, |h| h != resting);
            due.into_iter().map(|t| t.handle).collect()
        };
        assert!(due(&[("own", 23), ("a", 23), ("b", 1)], "").is_empty());
        // Those that are due soon come along, the fresh one does not.
        assert_eq!(due(&[("own", 24), ("a", 23), ("b", 1)], ""), ["own", "a"]);
        // A new handle is read alone.
        assert_eq!(due(&[("own", 23), ("a", 23)], ""), ["b"]);
        assert_eq!(due(&[], "own"), ["a", "b"]);
    }

    #[test]
    fn competitors_are_read_in_full_once_a_week() {
        // A Thursday (3). App 1 with index 0 to 3 has the weekdays 3, 4, 5 and 6.
        let now = parse("2026-12-10T08:00:00Z").unwrap();
        let full = |index, days: Option<i64>, scheduled| {
            let full = days.map(|d| db::to_text(now - TimeDelta::days(d)));
            let last = LastReads { complete: full.clone(), full };
            reads_all(&Target { handle: "a".into(), index }, 1, &last, now, scheduled)
        };
        assert!(full(0, Some(1), true));
        assert!(full(1, None, true));
        assert!(!full(1, Some(1), true));
        assert!(full(1, Some(7), false));
        // Index 7 is on Thursday again.
        assert!(full(7, Some(1), true));
        assert!(!full(7, Some(1), false));
    }

    #[test]
    fn three_tries_a_day() {
        let now = parse("2026-12-10T08:00:00Z").unwrap();
        let mut tries = Tries::default();
        assert!(tries.may_start(now));
        tries.fail(now);
        assert!(!tries.may_start(now) && tries.may_start(now + RETRY_AFTER));
        tries.fail(now);
        assert!(tries.on_last());
        tries.fail(now);
        assert!(!tries.may_start(now + RETRY_AFTER) && tries.may_start(now + EVERY));
    }
}
