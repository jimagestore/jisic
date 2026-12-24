//! Outgoing API calls.

pub mod app_store;
pub mod partner_api;
pub mod store_info;

use std::time::Duration;

use reqwest::StatusCode;
use reqwest::header::HeaderMap;
use tokio::sync::Mutex;
use tokio::time::Instant;

#[derive(Debug)]
pub enum SourceError {
    /// The key was refused. Holds the raw answer.
    Unauthorized(String),
    /// Any other answer we cannot use. `message` is short and goes to logs.
    Refused { message: String, raw: String },
    /// The API says the requested time is older than what it keeps.
    PastRetention(String),
    /// The site does not want automatic requests right now. Stop, do not try again.
    Blocked(String),
    Other(String),
}

impl std::fmt::Display for SourceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unauthorized(_) => f.write_str("the API rejected the key"),
            Self::Refused { message, .. }
            | Self::PastRetention(message)
            | Self::Blocked(message)
            | Self::Other(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for SourceError {}

impl SourceError {
    /// The answer as the API sent it, if there was one.
    pub fn raw(&self) -> Option<&str> {
        match self {
            Self::Unauthorized(raw) | Self::Refused { raw, .. } => Some(raw),
            Self::PastRetention(_) | Self::Blocked(_) | Self::Other(_) => None,
        }
    }
}

/// An error page can be huge, so its end is cut.
const MAX_RAW_CHARS: usize = 5_000;

/// Status line and body, as shown to the user.
fn raw_answer(status: StatusCode, body: &str) -> String {
    let body = body.trim();
    let mut raw = format!("HTTP {status}\n");
    match body.char_indices().nth(MAX_RAW_CHARS) {
        Some((end, _)) => {
            raw.push_str(&body[..end]);
            raw.push('…');
        }
        None if body.is_empty() => raw.push_str("(empty body)"),
        None => raw.push_str(body),
    }
    raw
}

/// Reads the body of an answer we cannot use.
async fn read_raw(response: reqwest::Response) -> String {
    let status = response.status();
    raw_answer(status, &response.text().await.unwrap_or_default())
}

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
    /// No documented limit. Slow on purpose.
    pub app_store: Limiter,
}

impl Default for Limiters {
    fn default() -> Self {
        Self {
            partner_api: Limiter::new(Duration::from_millis(260)),
            store_info: Limiter::new(Duration::from_millis(6_100)),
            app_store: Limiter::new(Duration::from_secs(1)),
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
                let message = "the API is rate limiting us".into();
                (SourceError::Refused { message, raw: read_raw(r).await }, pause)
            }
            Ok(r) if r.status().is_server_error() => {
                let message = format!("the API answered {}", r.status());
                (SourceError::Refused { message, raw: read_raw(r).await }, backoff)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raw_answer_keeps_the_body_and_cuts_a_huge_one() {
        let status = StatusCode::UNAUTHORIZED;
        assert_eq!(
            raw_answer(status, "{\"error\":\"unauthorized\"}\n"),
            "HTTP 401 Unauthorized\n{\"error\":\"unauthorized\"}"
        );
        assert_eq!(raw_answer(status, ""), "HTTP 401 Unauthorized\n(empty body)");
        let cut = raw_answer(status, &"é".repeat(MAX_RAW_CHARS + 1));
        assert_eq!(cut.chars().filter(|&c| c == 'é').count(), MAX_RAW_CHARS);
        assert!(cut.ends_with('…'));
    }
}
