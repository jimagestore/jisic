//! Shared state of jobs and request handlers.

use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::SqlitePool;
use tokio::sync::{Mutex, Notify, mpsc, watch};
use tokio::time::{Duration, Instant};

use crate::apps::Registry;
use crate::auth::Auth;
use crate::config::Config;
use crate::db;
use crate::secrets::Secrets;
use crate::sources::Limiters;
use crate::store::Store;

/// Shortest time between the end of a sync and a refresh asked by a viewer.
const REFRESH_GAP: Duration = Duration::from_secs(60);
/// The same for reviews. A crawl needs many more requests.
const CRAWL_GAP: Duration = Duration::from_secs(600);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncState {
    #[default]
    Idle,
    /// A viewer asked for a refresh and the job has not started it yet.
    Queued,
    Running,
    Done,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncStep {
    Events,
    Emails,
    Updating,
}

/// Live progress of the event sync of one app, kept in RAM only.
#[derive(Debug, Clone, Default, Serialize)]
pub struct SyncStatus {
    pub state: SyncState,
    /// Set while running.
    pub step: Option<SyncStep>,
    /// Events added by the last sync.
    pub new_events: u64,
    pub shops_done: u64,
    pub shops_total: u64,
    /// Events are complete back to this day. Null once all history is loaded.
    pub backfill_to: Option<String>,
    pub started_at: Option<String>,
    /// End of the last sync that went well.
    pub finished_at: Option<String>,
    /// A refresh is refused until then.
    pub next_refresh_at: Option<String>,
    pub error: Option<String>,
    #[serde(skip)]
    wait_until: Option<Instant>,
}

/// Seconds left until a time, or `None` when it is over.
fn seconds_until(time: Option<Instant>) -> Option<u64> {
    let left = time?.checked_duration_since(Instant::now())?;
    (!left.is_zero()).then_some(left.as_secs() + 1)
}

/// Start of a wait: for our own clock, and as a text for viewers.
fn wait_from(now: DateTime<Utc>, gap: Duration) -> (Option<Instant>, Option<String>) {
    (Some(Instant::now() + gap), Some(db::to_text(now + gap)))
}

impl SyncStatus {
    /// Queues a refresh, unless one is waiting or running already.
    /// Fails with the seconds to wait when the last sync is too recent.
    pub fn request(&mut self) -> Result<(), u64> {
        if matches!(self.state, SyncState::Queued | SyncState::Running) {
            return Ok(());
        }
        if let Some(left) = seconds_until(self.wait_until) {
            return Err(left);
        }
        self.state = SyncState::Queued;
        self.error = None;
        Ok(())
    }

    pub fn start(&mut self, now: String) {
        self.state = SyncState::Running;
        self.step = Some(SyncStep::Events);
        self.new_events = 0;
        self.started_at = Some(now);
        self.error = None;
    }

    /// Only a running sync has steps; emails are also fetched between syncs.
    pub fn enter(&mut self, step: SyncStep) {
        if self.state == SyncState::Running {
            self.step = Some(step);
        }
    }

    pub fn finish(&mut self) {
        self.state = SyncState::Done;
        self.step = None;
        self.error = None;
        let now = Utc::now();
        self.finished_at = Some(db::to_text(now));
        (self.wait_until, self.next_refresh_at) = wait_from(now, REFRESH_GAP);
    }

    pub fn fail(&mut self, error: String) {
        self.state = SyncState::Error;
        self.step = None;
        self.error = Some(error);
        // Trying again after an error needs no wait.
        (self.wait_until, self.next_refresh_at) = (None, None);
    }

    /// Later work went well, so an old error is over.
    pub fn recover(&mut self) {
        self.error = None;
        if self.state == SyncState::Error {
            self.state = SyncState::Idle;
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CrawlError {
    pub handle: String,
    pub message: String,
}

/// Live progress of the App Store crawl of one app, kept in RAM only.
#[derive(Debug, Clone, Default, Serialize)]
pub struct CrawlStatus {
    pub state: SyncState,
    /// The page being read. Set while running.
    pub handle: Option<String>,
    pub name: Option<String>,
    /// Place of this handle in the crawl, from 1.
    pub app_index: usize,
    pub app_total: usize,
    pub page: u32,
    /// Null for a quick read: it may stop at any page.
    pub page_total: Option<u32>,
    pub started_at: Option<String>,
    /// End of the last crawl of every handle.
    pub finished_at: Option<String>,
    pub next_refresh_at: Option<String>,
    /// Handles whose last crawl failed.
    pub errors: Vec<CrawlError>,
    #[serde(skip)]
    wait_until: Option<Instant>,
    /// The App Store refused the running crawl.
    #[serde(skip)]
    blocked: bool,
}

impl CrawlStatus {
    /// Queues a crawl, unless one is waiting or running already.
    /// Fails with the seconds to wait when the last crawl is too recent.
    pub fn request(&mut self) -> Result<(), u64> {
        if matches!(self.state, SyncState::Queued | SyncState::Running) {
            return Ok(());
        }
        if let Some(left) = seconds_until(self.wait_until) {
            return Err(left);
        }
        self.state = SyncState::Queued;
        Ok(())
    }

    pub fn start(&mut self, now: String) {
        self.state = SyncState::Running;
        self.started_at = Some(now);
        self.blocked = false;
    }

    /// Moves on to another handle. Its old error is over.
    pub fn enter(&mut self, handle: &str, name: &str, place: (usize, usize)) {
        (self.app_index, self.app_total) = place;
        self.handle = Some(handle.to_owned());
        self.name = Some(name.to_owned());
        (self.page, self.page_total) = (1, None);
        self.errors.retain(|e| e.handle != handle);
    }

    pub fn fail_handle(&mut self, handle: &str, message: String) {
        let handle = handle.to_owned();
        self.errors.push(CrawlError { handle, message });
    }

    /// `all`: every handle of the app was read, not only some of them.
    pub fn finish(&mut self, all: bool) {
        (self.handle, self.name, self.page_total) = (None, None, None);
        if !self.errors.is_empty() {
            self.state = SyncState::Error;
            if !self.blocked {
                // Trying again after an error needs no wait.
                (self.wait_until, self.next_refresh_at) = (None, None);
            }
            return;
        }
        self.state = SyncState::Done;
        if all {
            self.finished(Utc::now());
        }
    }

    /// Forgets errors of handles that are no longer in the config.
    pub fn keep_errors_of(&mut self, handles: &[String]) {
        self.errors.retain(|e| handles.contains(&e.handle));
        if self.errors.is_empty() && self.state == SyncState::Error {
            self.state = SyncState::Idle;
        }
    }

    /// Also used after a restart, with the time of the last crawl.
    pub fn finished(&mut self, at: DateTime<Utc>) {
        self.finished_at = Some(db::to_text(at));
        let age = (Utc::now() - at).to_std().unwrap_or_default();
        if let Some(left) = CRAWL_GAP.checked_sub(age) {
            (self.wait_until, self.next_refresh_at) = wait_from(Utc::now(), left);
        }
    }

    /// The App Store refused us, so nobody may ask again too soon.
    pub fn block(&mut self) {
        self.blocked = true;
        (self.wait_until, self.next_refresh_at) = wait_from(Utc::now(), CRAWL_GAP);
    }
}

/// Everything a viewer can follow live for one app.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Progress {
    pub events: SyncStatus,
    pub reviews: CrawlStatus,
}

#[derive(Clone)]
pub struct AppState {
    pub db: SqlitePool,
    pub http: reqwest::Client,
    pub config: Arc<Config>,
    pub apps: Arc<RwLock<Registry>>,
    pub secrets: Arc<Secrets>,
    pub store: Arc<RwLock<Store>>,
    pub auth: Arc<Auth>,
    pub limiters: Arc<Limiters>,
    /// Jobs write the progress of each app here, viewers watch it.
    pub progress: Arc<RwLock<HashMap<i64, watch::Sender<Progress>>>>,
    /// Serializes everything that changes `apps` or `store`.
    pub write: Arc<Mutex<()>>,
    /// Wakes sleeping sync loops after a settings change.
    pub wake: Arc<Notify>,
    /// Asks the job runner to start the loop of an app.
    pub start_app: mpsc::UnboundedSender<i64>,
    /// Turns true when the server stops, to end the open progress streams.
    pub stopping: Arc<watch::Sender<bool>>,
}

impl AppState {
    pub fn new(
        db: SqlitePool,
        config: Config,
        auth: Auth,
    ) -> anyhow::Result<(Self, mpsc::UnboundedReceiver<i64>)> {
        let (start_app, rx) = mpsc::unbounded_channel();
        let http = reqwest::Client::builder()
            .user_agent("jisic/0.1")
            .connect_timeout(std::time::Duration::from_secs(10))
            .timeout(std::time::Duration::from_secs(60))
            .build()?;
        let state = Self {
            db,
            http,
            config: Arc::new(config),
            apps: Arc::default(),
            secrets: Arc::default(),
            store: Arc::default(),
            auth: Arc::new(auth),
            limiters: Arc::default(),
            progress: Arc::default(),
            write: Arc::default(),
            wake: Arc::default(),
            start_app,
            stopping: Arc::default(),
        };
        Ok((state, rx))
    }

    pub fn progress(&self, app_id: i64) -> Progress {
        let progress = self.progress.read().unwrap();
        progress.get(&app_id).map(|p| p.borrow().clone()).unwrap_or_default()
    }

    fn update(&self, app_id: i64, change: impl FnOnce(&mut Progress)) {
        self.progress.write().unwrap().entry(app_id).or_default().send_modify(change);
    }

    pub fn update_sync(&self, app_id: i64, change: impl FnOnce(&mut SyncStatus)) {
        self.update(app_id, |p| change(&mut p.events));
    }

    pub fn update_crawl(&self, app_id: i64, change: impl FnOnce(&mut CrawlStatus)) {
        self.update(app_id, |p| change(&mut p.reviews));
    }

    pub fn watch_progress(&self, app_id: i64) -> watch::Receiver<Progress> {
        self.progress.write().unwrap().entry(app_id).or_default().subscribe()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_request_joins_the_first() {
        let mut status = SyncStatus::default();
        assert_eq!(status.request(), Ok(()));
        assert_eq!(status.state, SyncState::Queued);
        assert_eq!(status.request(), Ok(()));
        status.start("now".into());
        assert_eq!(status.request(), Ok(()));
        assert_eq!(status.state, SyncState::Running);
    }

    #[tokio::test(start_paused = true)]
    async fn waits_a_minute_after_a_sync_but_not_after_an_error() {
        let mut status = SyncStatus::default();
        status.start("now".into());
        status.finish();
        tokio::time::advance(Duration::from_secs(20)).await;
        assert_eq!(status.request(), Err(41));
        assert_eq!(status.state, SyncState::Done);

        let mut failed = status.clone();
        failed.fail("no answer".into());
        assert_eq!(failed.request(), Ok(()));
        assert_eq!((failed.state, failed.error), (SyncState::Queued, None));

        tokio::time::advance(Duration::from_secs(41)).await;
        assert_eq!(status.request(), Ok(()));
    }

    #[tokio::test(start_paused = true)]
    async fn a_crawl_can_be_asked_again_after_ten_minutes() {
        let mut status = CrawlStatus::default();
        assert_eq!(status.request(), Ok(()));
        // The second click joins the first.
        assert_eq!(status.request(), Ok(()));
        status.start("now".into());
        status.enter("a", "A", (1, 2));
        status.finish(true);
        assert!(matches!(status.request(), Err(600 | 601)));
        tokio::time::advance(Duration::from_secs(601)).await;
        assert_eq!(status.request(), Ok(()));
    }

    #[tokio::test(start_paused = true)]
    async fn a_failed_crawl_can_be_tried_at_once_unless_blocked() {
        let mut status = CrawlStatus::default();
        status.start("now".into());
        status.enter("a", "A", (1, 1));
        status.fail_handle("a", "page not found (404)".into());
        status.finish(true);
        assert_eq!(status.state, SyncState::Error);
        assert_eq!(status.request(), Ok(()));
        // The handle was removed from the config.
        let mut fixed = status.clone();
        fixed.state = SyncState::Error;
        fixed.keep_errors_of(&["b".into()]);
        assert_eq!((fixed.state, fixed.errors.len()), (SyncState::Idle, 0));

        status.start("now".into());
        status.enter("a", "A", (1, 1));
        assert!(status.errors.is_empty());
        status.fail_handle("a", "refused".into());
        status.block();
        status.finish(true);
        assert_eq!(status.request(), Err(601));
    }
}
