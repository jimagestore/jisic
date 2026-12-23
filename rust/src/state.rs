//! Shared state of jobs and request handlers.

use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use serde::Serialize;
use sqlx::SqlitePool;
use tokio::sync::{Mutex, Notify, mpsc, watch};
use tokio::time::{Duration, Instant};

use crate::apps::Registry;
use crate::auth::Auth;
use crate::config::Config;
use crate::secrets::Secrets;
use crate::sources::Limiters;
use crate::store::Store;

/// Shortest time between the end of a sync and a refresh asked by a viewer.
const REFRESH_GAP: Duration = Duration::from_secs(60);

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
    pub error: Option<String>,
    #[serde(skip)]
    pub finished: Option<Instant>,
}

impl SyncStatus {
    /// Queues a refresh, unless one is waiting or running already.
    /// Fails with the seconds to wait when the last sync is too recent.
    pub fn request(&mut self) -> Result<(), u64> {
        if matches!(self.state, SyncState::Queued | SyncState::Running) {
            return Ok(());
        }
        // After an error, trying again needs no wait.
        if self.state != SyncState::Error
            && let Some(left) = self.finished.and_then(|at| REFRESH_GAP.checked_sub(at.elapsed()))
        {
            return Err(left.as_secs() + 1);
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
        self.finished = Some(Instant::now());
    }

    pub fn fail(&mut self, error: String) {
        self.state = SyncState::Error;
        self.step = None;
        self.error = Some(error);
    }

    /// Later work went well, so an old error is over.
    pub fn recover(&mut self) {
        self.error = None;
        if self.state == SyncState::Error {
            self.state = SyncState::Idle;
        }
    }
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
    pub sync: Arc<RwLock<HashMap<i64, watch::Sender<SyncStatus>>>>,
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
            sync: Arc::default(),
            write: Arc::default(),
            wake: Arc::default(),
            start_app,
            stopping: Arc::default(),
        };
        Ok((state, rx))
    }

    pub fn sync_status(&self, app_id: i64) -> SyncStatus {
        self.sync
            .read()
            .unwrap()
            .get(&app_id)
            .map(|s| s.borrow().clone())
            .unwrap_or_default()
    }

    pub fn update_sync(&self, app_id: i64, change: impl FnOnce(&mut SyncStatus)) {
        self.sync.write().unwrap().entry(app_id).or_default().send_modify(change);
    }

    pub fn watch_sync(&self, app_id: i64) -> watch::Receiver<SyncStatus> {
        self.sync.write().unwrap().entry(app_id).or_default().subscribe()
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
}
