//! Public pages of the Shopify App Store. For now only the numbers at the top
//! of a review page, to check a handle in Settings.

use std::sync::LazyLock;

use regex::Regex;
use serde::Serialize;
use serde_json::Value;

use super::{SourceError, read_raw, send};
use crate::state::AppState;

const HOST: &str = "https://apps.shopify.com";

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Listing {
    pub name: String,
    /// As shown on the page. Empty when the app has no rating yet.
    pub rating: String,
    pub reviews: u64,
}

/// Reads the listing of a handle, or `None` when there is no such app.
/// The handle must be valid already: it becomes a part of the URL.
pub async fn fetch_listing(
    state: &AppState,
    handle: &str,
) -> Result<Option<Listing>, SourceError> {
    let path = format!("/{handle}/reviews");
    let url = format!("{HOST}{path}");
    // One try only. When the App Store refuses, do not push it.
    let response = send(&state.limiters.app_store, 1, || state.http.get(&url)).await?;
    // An app that is gone can lead to another page.
    if response.status() == 404 || response.url().path() != path {
        return Ok(None);
    }
    if !response.status().is_success() {
        return Err(SourceError::Refused {
            message: format!("the App Store answered {}", response.status()),
            raw: read_raw(response).await,
        });
    }
    let page = response.text().await?;
    match parse_listing(&page) {
        Some(listing) => Ok(Some(listing)),
        None => Err(SourceError::Other("cannot read the App Store page".into())),
    }
}

fn parse_listing(page: &str) -> Option<Listing> {
    static DATA: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?s)<script type="application/ld\+json">(.*?)</script>"#).unwrap()
    });
    static TOTAL: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?s)<h2[^>]*>\s*<span[^>]*>\s*Reviews\s*</span>\s*<span[^>]*>\s*\(([\d,]+)\)")
            .unwrap()
    });
    static RATING: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?s)Overall rating.{0,400}?aria-label="([\d.]+) out of 5 stars""#).unwrap()
    });
    // The structured data has no rating for some apps, so only the name is taken from it.
    let name = DATA.captures_iter(page).find_map(|c| {
        let data: Value = serde_json::from_str(&c[1]).ok()?;
        Some(data["name"].as_str()?.to_owned())
    })?;
    let reviews = TOTAL.captures(page)?[1].replace(',', "").parse().ok()?;
    let rating = RATING.captures(page).map(|c| c[1].to_owned()).unwrap_or_default();
    Some(Listing {
        name,
        rating: if reviews == 0 { String::new() } else { rating },
        reviews,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = r#"
        <script type="application/ld+json">{"@type":"SoftwareApplication","name":"Labels & More"}</script>
        <h1><a href="/labels">Labels &amp; More</a></h1>
        <h2 class="a">
          <span class="b"> Reviews </span> <span class="c"> (1,206) </span>
        </h2>
        <div>Overall rating</div><div><div aria-label="4.8 out of 5 stars"> 4.8 </div></div>
        <div aria-label="1 out of 5 stars"></div>"#;

    #[test]
    fn reads_the_top_of_a_review_page() {
        let listing = parse_listing(PAGE).unwrap();
        assert_eq!(listing.name, "Labels & More");
        assert_eq!(listing.rating, "4.8");
        assert_eq!(listing.reviews, 1206);
    }

    #[test]
    fn an_app_without_reviews_has_no_rating() {
        let listing = parse_listing(&PAGE.replace("1,206", "0")).unwrap();
        assert_eq!((listing.rating.as_str(), listing.reviews), ("", 0));
    }

    #[test]
    fn another_page_is_refused() {
        assert_eq!(parse_listing("<html><h1>Check that you are human</h1></html>"), None);
    }
}
