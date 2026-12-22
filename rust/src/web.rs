//! Serves the built web page. Release builds embed it, debug builds read the disk.

use axum::http::{HeaderName, HeaderValue, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use rust_embed::RustEmbed;

#[derive(RustEmbed)]
#[folder = "../svelte/dist"]
struct Dist;

pub async fn fallback(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    let is_asset = path.starts_with("assets/");
    let (name, file) = match Dist::get(path).filter(|_| !path.is_empty()) {
        Some(file) => (path, Some(file)),
        // A missing asset is an error; any other path is a page of the app.
        None if is_asset => return StatusCode::NOT_FOUND.into_response(),
        None => ("index.html", Dist::get("index.html")),
    };
    let Some(file) = file else {
        let text = "The web page is not built yet. Run `just build`, or use `just dev`.";
        return (StatusCode::NOT_FOUND, text).into_response();
    };
    // Asset names contain a hash of their content.
    let cache = if is_asset {
        "public, max-age=31536000, immutable"
    } else {
        "no-cache"
    };
    let mime = mime_guess::from_path(name).first_or_octet_stream();
    (
        [
            (header::CONTENT_TYPE, mime.as_ref().to_owned()),
            (header::CACHE_CONTROL, cache.to_owned()),
        ],
        file.data,
    )
        .into_response()
}

/// App icons come from any https host, everything else from this server.
const CSP: &str = "default-src 'self'; img-src 'self' https: data:; \
                   style-src 'self' 'unsafe-inline'; font-src 'self' data:; \
                   frame-ancestors 'none'; base-uri 'none'; form-action 'self'";

pub async fn security_headers(mut response: Response) -> Response {
    for (name, value) in [
        ("content-security-policy", CSP),
        ("x-content-type-options", "nosniff"),
        ("referrer-policy", "no-referrer"),
    ] {
        response.headers_mut().insert(
            HeaderName::from_static(name),
            HeaderValue::from_static(value),
        );
    }
    response
}
