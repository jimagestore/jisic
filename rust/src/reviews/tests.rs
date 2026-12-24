use chrono::NaiveDate;
use regex::Regex;

use super::analyze::reasons_of;
use super::*;

fn day(text: &str) -> NaiveDate {
    text.parse().unwrap()
}

fn review(id: i64, stars: u8, posted: &str, first_crawl_id: i64) -> Review {
    Review { id, stars, posted: day(posted), first_crawl_id }
}

fn change(review_id: i64, kind: ChangeKind, crawl_id: i64, on: &str) -> Change {
    Change { review_id, kind, crawl_id, day: day(on) }
}

const DECEMBER: (&str, &str) = ("2026-12-01", "2026-12-31");

fn december(reviews: &[Review], changes: &[Change]) -> [(u32, u32, u32, u32); 3] {
    count(reviews, changes, (day(DECEMBER.0), day(DECEMBER.1)))
        .map(|c| (c.gain, c.new, c.back, c.archived))
}

#[test]
fn counts_by_the_latest_stars() {
    let reviews = [
        review(1, 5, "2026-12-01", 1),
        review(2, 4, "2026-12-31", 1),
        review(3, 3, "2026-12-05", 1),
        review(4, 1, "2026-11-30", 1),
    ];
    assert_eq!(december(&reviews, &[]), [(1, 1, 0, 0), (2, 2, 0, 0), (0, 0, 0, 0)]);
}

#[test]
fn a_review_counts_once_however_often_it_moves() {
    use ChangeKind::{Archived, Back};
    let reviews = [1, 2, 3].map(|id| review(id, 5, "2026-10-01", 1));
    let changes = [
        // Gone at the end.
        change(1, Archived, 2, "2026-12-02"),
        change(1, Back, 3, "2026-12-03"),
        change(1, Archived, 4, "2026-12-04"),
        // Was gone before, here at the end.
        change(2, Archived, 1, "2026-11-20"),
        change(2, Back, 2, "2026-12-02"),
        // Moved, but ends as it started.
        change(3, Archived, 2, "2026-12-02"),
        change(3, Back, 3, "2026-12-03"),
    ];
    assert_eq!(december(&reviews, &changes)[0], (1, 0, 1, 1));
}

#[test]
fn a_review_shown_late_is_new_and_not_back() {
    use ChangeKind::{Archived, Back};
    // Posted on the 5th, first seen on the 10th by crawl 7.
    let seen_late = [change(1, Back, 7, "2026-12-10")];
    let new = [review(1, 5, "2026-12-05", 7)];
    assert_eq!(december(&new, &seen_late)[0], (1, 1, 0, 0));
    let gone = [seen_late[0].clone(), change(1, Archived, 8, "2026-12-20")];
    assert_eq!(december(&new, &gone)[0], (1, 1, 0, 1));
    // Posted before the period: nothing tells it from a real return.
    let old = [review(1, 5, "2026-11-05", 7)];
    assert_eq!(december(&old, &seen_late)[0], (1, 0, 1, 0));
}

#[test]
fn columns_add_up_to_the_whole_range() {
    let reviews = [
        review(1, 5, "2026-11-30", 1),
        review(2, 1, "2026-12-01", 1),
        review(3, 5, "2026-12-07", 1),
        review(4, 5, "2026-12-08", 1),
        review(5, 5, "2026-12-15", 1),
    ];
    let starts = ["2026-12-01", "2026-12-08", "2026-12-15"].map(day);
    assert_eq!(new_per_column(&reviews, &starts), [2, 1]);
}

#[test]
fn estimates_the_day_of_an_edited_review() {
    let dates = PostedDates::new([
        (100, "December 1, 2026"),
        (200, "December 11, 2026"),
        (150, "Edited December 30, 2026"),
    ]);
    let posted = |id, text| {
        let p = dates.posted(id, text).unwrap();
        (p.day.to_string(), p.estimated)
    };
    assert_eq!(posted(150, "December 7, 2026"), ("2026-12-07".into(), false));
    assert_eq!(posted(150, "Edited December 30, 2026"), ("2026-12-06".into(), true));
    // Never after the edit.
    assert_eq!(posted(150, "Edited December 3, 2026"), ("2026-12-03".into(), true));
    // Outside of what we know.
    assert_eq!(posted(50, "Edited December 30, 2026"), ("2026-12-01".into(), true));
    assert_eq!(posted(250, "Edited December 30, 2026"), ("2026-12-11".into(), true));
    assert_eq!(dates.posted(1, "yesterday"), None);
    let alone = PostedDates::default().posted(1, "Edited December 30, 2026").unwrap();
    assert_eq!(alone.day, day("2026-12-30"));
}

fn patterns() -> Vec<Regex> {
    ["(?i)support|answer", "(?i)crash|lost"].map(|p| Regex::new(p).unwrap()).into()
}

const CODES: [&str; 2] = ["support", "bug"];

#[test]
fn picked_reasons_replace_the_guess() {
    let body = "Support never answered and I lost my files.";
    let reasons = |picked: Option<&[&str]>| {
        let picked: Option<Vec<String>> =
            picked.map(|p| p.iter().map(|c| (*c).to_owned()).collect());
        reasons_of(body, picked.as_deref(), &CODES, &patterns())
    };
    assert_eq!(reasons(None), [0, 1]);
    assert_eq!(reasons(Some(&["bug"])), [1]);
    // Nothing picked: it counts as Other.
    assert_eq!(reasons(Some(&[])), [0usize; 0]);
    // The code of a reason that was removed from the config.
    assert_eq!(reasons(Some(&["price", "support"])), [0]);
}

#[test]
fn counts_and_quotes_reasons() {
    let bodies = [
        "I want a popup.",
        "Works in v2.5. It lost my files! No answer from support.",
        "",
        "Nobody answers.",
        "Bad\nIt crashes",
    ];
    let reviews: Vec<_> =
        bodies.iter().map(|b| (*b, reasons_of(b, None, &CODES, &patterns()))).collect();
    let counts = count_reasons(&reviews, &["Slow support", "Bug"], &patterns());
    let shown: Vec<_> =
        counts.iter().map(|c| (c.name.as_str(), c.count, c.quote.as_deref())).collect();
    assert_eq!(
        shown,
        [
            ("Slow support", 2, Some("No answer from support.")),
            // The newest review with a bug is quoted above already.
            ("Bug", 2, Some("It crashes")),
            ("Other", 2, Some("I want a popup.")),
        ]
    );
    assert_eq!(count_reasons(&[], &["Bug"], &patterns()), []);
    // Every review is quoted once at most.
    let counts = count_reasons(&reviews[1..2], &["Slow support", "Bug"], &patterns());
    assert_eq!(counts[1].quote, None);
}
