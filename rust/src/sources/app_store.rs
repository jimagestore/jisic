//! Public review pages of the Shopify App Store: ten reviews a page, newest first.

use std::sync::LazyLock;

use regex::Regex;
use scraper::{ElementRef, Html, Node, Selector};
use serde::Serialize;
use serde_json::Value;

use super::{SourceError, read_raw, retry_after};
use crate::reviews::{RawReply, RawReview};
use crate::state::AppState;

const HOST: &str = "https://apps.shopify.com";
pub const REVIEWS_PER_PAGE: u32 = 10;

/// Numbers at the top of every review page.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Header {
    pub name: String,
    /// As shown on the page. Empty when the app has no rating yet.
    pub rating: String,
    pub total: u32,
    /// Number of reviews with 1, 2, 3, 4 and 5 stars.
    #[serde(skip)]
    pub stars: [u32; 5],
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ReviewPage {
    pub header: Header,
    /// Empty after the last page.
    pub reviews: Vec<RawReview>,
}

/// Reads one page, or `None` when there is no such app.
/// The handle must be valid already: it becomes a part of the URL.
pub async fn fetch_page(
    state: &AppState,
    handle: &str,
    page: u32,
) -> Result<Option<ReviewPage>, SourceError> {
    let path = format!("/{handle}/reviews");
    // Without `locale` the format of dates follows the caller.
    let url = format!("{HOST}{path}?sort_by=newest&locale=en&page={page}");
    let limiter = &state.limiters.app_store;
    limiter.wait().await;
    let response = state.http.get(&url).send().await?;
    let status = response.status();
    // An app that is gone can lead to another page.
    if status == 404 || (status.is_success() && response.url().path() != path) {
        return Ok(None);
    }
    // When the App Store refuses, do not push it.
    let challenged = response.headers().contains_key("cf-mitigated");
    if status == 403 || status == 429 || challenged {
        if let Some(pause) = retry_after(response.headers()) {
            limiter.pause(pause).await;
        }
        let code = status.as_u16();
        return Err(SourceError::Blocked(format!("the App Store refused us ({code})")));
    }
    if !status.is_success() {
        return Err(SourceError::Refused {
            message: format!("the App Store answered {status}"),
            raw: read_raw(response).await,
        });
    }
    let html = response.text().await?;
    match parse_page(&html) {
        Some(page) => Ok(Some(page)),
        None if html.to_lowercase().contains("captcha") => Err(SourceError::Blocked(
            "the App Store asks to prove we are human".into(),
        )),
        None => Err(SourceError::Other("cannot read the App Store page".into())),
    }
}

fn selector(css: &str) -> Selector {
    Selector::parse(css).expect("valid selector")
}

/// `None` when something is not where it should be. A review that is skipped
/// would look like an archived one.
fn parse_page(html: &str) -> Option<ReviewPage> {
    static REVIEW: LazyLock<Selector> = LazyLock::new(|| selector("[data-review-content-id]"));
    let doc = Html::parse_document(html);
    Some(ReviewPage {
        header: parse_header(&doc)?,
        reviews: doc.select(&REVIEW).map(parse_review).collect::<Option<_>>()?,
    })
}

fn number(text: &str) -> Option<u32> {
    text.replace(',', "").trim().parse().ok()
}

fn parse_header(doc: &Html) -> Option<Header> {
    static DATA: LazyLock<Selector> =
        LazyLock::new(|| selector(r#"script[type="application/ld+json"]"#));
    static TITLE: LazyLock<Selector> = LazyLock::new(|| selector("h2"));
    static TOTAL: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^Reviews \(([\d,]+)\)$").unwrap());
    static RATING: LazyLock<Selector> =
        LazyLock::new(|| selector(r#"[aria-label$=" out of 5 stars"]"#));
    static LEVEL: LazyLock<Selector> =
        LazyLock::new(|| selector(r#"a[href*="ratings%5B%5D="][aria-label$="total reviews"]"#));

    // The structured data has no rating for some apps, so only the name is taken from it.
    let name = doc.select(&DATA).find_map(|script| {
        let data: Value = serde_json::from_str(&script.text().collect::<String>()).ok()?;
        Some(data["name"].as_str()?.to_owned())
    })?;
    let total = doc
        .select(&TITLE)
        .find_map(|h| number(&TOTAL.captures(&one_line(h))?[1]))?;

    let mut stars = [0; 5];
    for link in doc.select(&LEVEL) {
        let level: usize = link.attr("href")?.rsplit("%5D=").next()?.get(..1)?.parse().ok()?;
        // The text is short ("3.0K"), the label is exact.
        let count = number(link.attr("aria-label")?.split(' ').next()?)?;
        *stars.get_mut(level.checked_sub(1)?)? = count;
    }
    // The first one on the page is the overall rating.
    let rating = doc.select(&RATING).next().and_then(|e| e.attr("aria-label"));
    let rating = rating.and_then(|r| r.split(' ').next()).unwrap_or_default();
    Some(Header {
        name,
        rating: if total == 0 { String::new() } else { rating.to_owned() },
        total,
        stars,
    })
}

fn parse_review(review: ElementRef) -> Option<RawReview> {
    static STARS: LazyLock<Selector> =
        LazyLock::new(|| selector(r#"[role="img"][aria-label$=" out of 5 stars"]"#));
    static TEXT: LazyLock<Selector> = LazyLock::new(|| selector("[data-truncate-content-copy]"));
    static REPLY: LazyLock<Selector> = LazyLock::new(|| selector("[data-merchant-review-reply]"));
    static REPLY_BODY: LazyLock<Selector> = LazyLock::new(|| selector("[data-reply-id]"));
    static SHOP: LazyLock<Selector> = LazyLock::new(|| selector("span[title]"));
    static DATE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?:Edited )?[A-Z][a-z]+ \d{1,2}, \d{4}").unwrap());

    let stars = review.select(&STARS).next()?;
    let date = stars.next_siblings().filter_map(ElementRef::wrap).next()?;
    let shop = review.select(&SHOP).next()?;
    let mut about: Vec<String> = ElementRef::wrap(shop.parent()?)?
        .next_siblings()
        .filter_map(ElementRef::wrap)
        .map(one_line)
        .collect();
    let usage_text = match about.iter().position(|line| line.ends_with("using the app")) {
        Some(i) => about.remove(i),
        None => String::new(),
    };

    let reply_box = review.select(&REPLY).next();
    let reply = match reply_box.and_then(|r| Some((r, r.select(&REPLY_BODY).next()?))) {
        None => None,
        Some((reply_box, body)) => Some(RawReply {
            id: body.attr("data-reply-id")?.parse().ok()?,
            // The date is above the text of the reply.
            date_text: DATE.find(&one_line(reply_box))?.as_str().to_owned(),
            body: body.select(&TEXT).next().map(lines).unwrap_or_default(),
        }),
    };
    let body = review
        .select(&TEXT)
        .find(|text| reply_box.is_none_or(|r| !text.ancestors().any(|a| a.id() == r.id())));
    Some(RawReview {
        id: review.attr("data-review-content-id")?.parse().ok()?,
        stars: stars.attr("aria-label")?.split(' ').next()?.parse().ok()?,
        date_text: DATE.find(&one_line(date))?.as_str().to_owned(),
        shop_name: shop.attr("title")?.trim().to_owned(),
        country: about.into_iter().next().unwrap_or_default(),
        usage_text,
        body: body.map(lines).unwrap_or_default(),
        reply,
    })
}

fn squeeze(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn one_line(element: ElementRef) -> String {
    squeeze(&element.text().collect::<Vec<_>>().join(" "))
}

/// Text with the line breaks that a reader sees.
fn lines(element: ElementRef) -> String {
    let mut text = String::new();
    for node in element.descendants() {
        match node.value() {
            // Line breaks inside a text node are only formatting of the HTML.
            Node::Text(t) => text.push_str(&t.replace(['\n', '\r'], " ")),
            Node::Element(e) if matches!(e.name(), "br" | "p" | "li") => text.push('\n'),
            _ => {}
        }
    }
    let lines: Vec<String> = text.lines().map(squeeze).filter(|l| !l.is_empty()).collect();
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Same structure as the real page. All names and texts are made up.
    const PAGE: &str = include_str!("../../tests/fixtures/app_store_reviews.html");

    #[test]
    fn reads_the_top_of_a_page() {
        let header = parse_page(PAGE).unwrap().header;
        assert_eq!(header.name, "Labels & More");
        assert_eq!((header.rating.as_str(), header.total), ("4.8", 1206));
        // "1.2K" on the page.
        assert_eq!(header.stars, [1, 2, 0, 3, 1200]);
    }

    #[test]
    fn reads_every_kind_of_review() {
        let reviews = parse_page(PAGE).unwrap().reviews;
        let base = RawReview {
            id: 500,
            stars: 5,
            date_text: "December 23, 2026".into(),
            shop_name: "Fox & Fern".into(),
            country: "United Kingdom".into(),
            usage_text: "About 2 months using the app".into(),
            body: "Easy to use.".into(),
            reply: None,
        };
        assert_eq!(reviews[0], base);
        let edited = RawReview {
            id: 490,
            stars: 2,
            date_text: "Edited December 5, 2026".into(),
            shop_name: "My Store".into(),
            country: "Canada".into(),
            usage_text: "3 days using the app".into(),
            body: "Labels are cut off.\nSupport did not help.\nStill waiting.".into(),
            reply: Some(RawReply {
                id: 77,
                date_text: "December 6, 2026".into(),
                body: "Hi,\nWe fixed it on January 1, 2027.".into(),
            }),
        };
        assert_eq!(reviews[1], edited);
        let short = RawReview {
            id: 480,
            stars: 4,
            date_text: "November 30, 2026".into(),
            shop_name: "Oak".into(),
            country: "Norway".into(),
            ..Default::default()
        };
        assert_eq!(reviews[2], short);
        assert_eq!(reviews.len(), 3);
    }

    #[test]
    fn an_app_without_reviews_has_no_rating() {
        let header = parse_page(&PAGE.replace("(1,206)", "(0)")).unwrap().header;
        assert_eq!((header.rating.as_str(), header.total), ("", 0));
    }

    #[test]
    fn another_page_is_refused() {
        assert_eq!(parse_page("<html><h1>Check that you are human</h1></html>"), None);
        // One review that cannot be read makes the whole page unusable.
        assert_eq!(parse_page(&PAGE.replace("November 30, 2026", "yesterday")), None);
    }
}
