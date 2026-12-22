//! Shared state of jobs and request handlers.

use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use sqlx::SqlitePool;
use tokio::sync::{Mutex, Notify, mpsc};

use crate::apps::Registry;
use crate::auth::Auth;
use crate::config::Config;
use crate::secrets::Secrets;
use crate::sources::Limiters;
use crate::store::Store;

/// Live progress of one app, kept in RAM only.
#[derive(Debug, Clone, Default)]
pub struct SyncStatus {
    pub running: bool,
    pub error: Option<String>,
    /// Events added by the last sync.
    pub new_events: u64,
    pub shops_done: u64,
    pub shops_total: u64,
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
    pub sync: Arc<RwLock<HashMap<i64, SyncStatus>>>,
    /// Serializes everything that changes `apps` or `store`.
    pub write: Arc<Mutex<()>>,
    /// Wakes sleeping sync loops after a settings change.
    pub wake: Arc<Notify>,
    /// Asks the job runner to start the loop of an app.
    pub start_app: mpsc::UnboundedSender<i64>,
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
        };
        Ok((state, rx))
    }

    pub fn sync_status(&self, app_id: i64) -> SyncStatus {
        self.sync
            .read()
            .unwrap()
            .get(&app_id)
            .cloned()
            .unwrap_or_default()
    }

    pub fn update_sync(&self, app_id: i64, change: impl FnOnce(&mut SyncStatus)) {
        change(self.sync.write().unwrap().entry(app_id).or_default());
    }
}
