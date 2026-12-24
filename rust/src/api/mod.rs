//! HTTP API.

pub mod meta;
pub mod refresh;
pub mod reviews;
pub mod series;
pub mod settings;
pub mod stats;
pub mod warnings;

use axum::Json;
use axum::Router;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use serde_json::json;

use crate::apps::FieldError;
use crate::state::AppState;

#[derive(Debug)]
pub enum ApiError {
    Unauthorized,
    NotFound,
    BadRequest(String),
    Conflict(&'static str),
    /// A service we depend on did not give a usable answer.
    Upstream(String),
    /// Problems with specific form fields.
    Invalid(Vec<FieldError>),
    TooManyAttempts(u64),
    /// Seconds until a refresh is allowed again.
    TooSoon(u64),
    Internal(anyhow::Error),
}

impl ApiError {
    pub fn field(field: &str, message: impl Into<String>) -> Self {
        Self::Invalid(vec![FieldError::new(field, message)])
    }
}

impl<E: Into<anyhow::Error>> From<E> for ApiError {
    fn from(e: E) -> Self {
        Self::Internal(e.into())
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, body) = match self {
            Self::Unauthorized => (
                StatusCode::UNAUTHORIZED,
                json!({ "error": "Sign in to continue." }),
            ),
            Self::NotFound => (StatusCode::NOT_FOUND, json!({ "error": "Not found." })),
            Self::BadRequest(m) => (StatusCode::BAD_REQUEST, json!({ "error": m })),
            Self::Upstream(m) => (StatusCode::BAD_GATEWAY, json!({ "error": m })),
            Self::Conflict(m) => (StatusCode::CONFLICT, json!({ "error": m })),
            Self::Invalid(fields) => (
                StatusCode::UNPROCESSABLE_ENTITY,
                json!({ "error": "Some fields need fixing.", "fields": fields }),
            ),
            Self::TooManyAttempts(seconds) => return wait_first("Too many attempts.", seconds),
            Self::TooSoon(seconds) => return wait_first("The last refresh just ended.", seconds),
            Self::Internal(e) => {
                tracing::error!("Request failed: {e:#}");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    json!({ "error": "Something went wrong. See the server log." }),
                )
            }
        };
        (status, Json(body)).into_response()
    }
}

fn wait_first(error: &str, seconds: u64) -> Response {
    let body = json!({ "error": error, "retry_after": seconds });
    let retry_after = [(header::RETRY_AFTER, HeaderValue::from(seconds))];
    (StatusCode::TOO_MANY_REQUESTS, retry_after, Json(body)).into_response()
}

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/api/meta", get(meta::get))
        .route("/api/stats", get(stats::get))
        .route("/api/series", get(series::get))
        .route("/api/reviews", get(reviews::get))
        .route("/api/reviews/series", get(reviews::get_series))
        .route("/api/warnings", get(warnings::get))
        .route("/api/refresh", post(refresh::refresh))
        .route("/api/progress", get(refresh::progress))
        .merge(settings::router())
        .route("/api/{*path}", axum::routing::any(async || ApiError::NotFound))
        .layer(axum::middleware::map_response(no_store))
        .with_state(state)
}

/// Numbers and settings are private and change often.
async fn no_store(mut response: Response) -> Response {
    let value = HeaderValue::from_static("no-store");
    response.headers_mut().insert(header::CACHE_CONTROL, value);
    response
}
