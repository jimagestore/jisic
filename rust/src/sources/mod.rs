//! Outgoing API calls.

pub mod partner_api;
pub mod store_info;

use std::time::Duration;

use reqwest::header::HeaderMap;
use tokio::sync::Mutex;
use tokio::time::Instant;

#[derive(Debug)]
pub enum SourceError {
    /// The key was refused.
    Unauthorized,
    /// The API says the requested time is older than what it keeps.
    PastRetention(String),
    Other(String),
}

impl std::fmt::Display for SourceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unauthorized => f.write_str("the API rejected the key"),
            Self::PastRetention(m) | Self::Other(m) => f.write_str(m),
        }
    }
}

impl std::error::Error for SourceError {}

impl From<reqwest::Error> for SourceError {
    fn from(e: reqwest::Error) -> Self {
        // The URL holds the partner id, which is noise in messages.
        let e = e.without_url();
        Self::Other(if e.is_timeout() {
            "the API did not answer in time".into()
        } else if e.is_connect() {
            "cannot connect to the API".into()
        } else {
            e.to_string()
        })
    }
}

/// Keeps a minimum gap between requests, shared by every app.
pub struct Limiter {
    gap: Duration,
    next: Mutex<Option<Instant>>,
}

impl Limiter {
    fn new(gap: Duration) -> Self {
        Self {
            gap,
            next: Mutex::new(None),
        }
    }

    pub async fn wait(&self) {
        let start = {
            let mut next = self.next.lock().await;
            let now = Instant::now();
            let start = next.map_or(now, |n| n.max(now));
            *next = Some(start + self.gap);
            start
        };
        tokio::time::sleep_until(start).await;
    }

    /// Holds back every caller after a 429.
    async fn pause(&self, pause: Duration) {
        let mut next = self.next.lock().await;
        let until = Instant::now() + pause;
        *next = Some(next.map_or(until, |n| n.max(until)));
    }
}

pub struct Limiters {
    /// Documented limit: 4 requests per second.
    pub partner_api: Limiter,
    /// Documented limit: 10 requests per minute.
    pub store_info: Limiter,
}

impl Default for Limiters {
    fn default() -> Self {
        Self {
            partner_api: Limiter::new(Duration::from_millis(260)),
            store_info: Limiter::new(Duration::from_millis(6_100)),
        }
    }
}

fn retry_after(headers: &HeaderMap) -> Option<Duration> {
    let seconds: u64 = headers.get("retry-after")?.to_str().ok()?.trim().parse().ok()?;
    Some(Duration::from_secs(seconds.min(300)))
}

/// Sends a request, waiting and trying again on 429, 5xx and network errors.
async fn send(
    limiter: &Limiter,
    attempts: u32,
    build: impl Fn() -> reqwest::RequestBuilder,
) -> Result<reqwest::Response, SourceError> {
    let mut attempt = 1;
    loop {
        limiter.wait().await;
        let backoff = Duration::from_secs(1 << attempt.min(5));
        let (error, pause) = match build().send().await {
            Ok(r) if r.status() == 429 => {
                let pause = retry_after(r.headers()).unwrap_or(backoff);
                tracing::warn!("Rate limited, waiting {pause:?}");
                limiter.pause(pause).await;
                (SourceError::Other("the API is rate limiting us".into()), pause)
            }
            Ok(r) if r.status().is_server_error() => {
                let message = format!("the API answered {}", r.status());
                (SourceError::Other(message), backoff)
            }
            Ok(r) => return Ok(r),
            Err(e) => (e.into(), backoff),
        };
        if attempt >= attempts {
            return Err(error);
        }
        attempt += 1;
        tokio::time::sleep(pause).await;
    }
}
