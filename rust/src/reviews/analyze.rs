//! Numbers of one period, and per column of the chart.

use std::collections::{HashMap, HashSet};

use chrono::NaiveDate;
use regex::Regex;
use serde::Serialize;

use super::diff::ChangeKind;
use super::prepare::{Review, StarGroup};

/// Each number counts reviews: one that goes away and comes back many times
/// counts once at most.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Counts {
    /// `new` + `back`.
    pub gain: u32,
    pub new: u32,
    pub back: u32,
    pub archived: u32,
}

/// An `archived` or `back` row, with the day of its crawl.
#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    pub review_id: i64,
    pub kind: ChangeKind,
    pub crawl_id: i64,
    pub day: NaiveDate,
}

/// Counts of one app in a period, in the order of `StarGroup::ALL`. Both days
/// are included.
pub fn count(
    reviews: &[Review],
    changes: &[Change],
    (from, to): (NaiveDate, NaiveDate),
) -> [Counts; 3] {
    let inside = |day: NaiveDate| from <= day && day <= to;
    let by_id: HashMap<i64, &Review> = reviews.iter().map(|r| (r.id, r)).collect();
    let mut totals: HashMap<i64, i32> = HashMap::new();
    for change in changes.iter().filter(|c| inside(c.day)) {
        let Some(review) = by_id.get(&change.review_id) else {
            continue;
        };
        let step = match change.kind {
            ChangeKind::Archived => -1,
            // Shown late by the App Store: it is new, so it is not also back.
            ChangeKind::Back
                if change.crawl_id == review.first_crawl_id && inside(review.posted) =>
            {
                0
            }
            ChangeKind::Back => 1,
            ChangeKind::Edited => 0,
        };
        *totals.entry(change.review_id).or_default() += step;
    }
    StarGroup::ALL.map(|group| {
        let mut counts = Counts::default();
        for review in reviews.iter().filter(|r| StarGroup::of(r.stars) == group) {
            counts.new += u32::from(inside(review.posted));
            match totals.get(&review.id) {
                Some(1..) => counts.back += 1,
                Some(..=-1) => counts.archived += 1,
                _ => {}
            }
        }
        counts.gain = counts.new + counts.back;
        counts
    })
}

/// New reviews of any stars per column. `starts` holds the first day of every
/// column, then the day after the last one.
pub fn new_per_column(reviews: &[Review], starts: &[NaiveDate]) -> Vec<u32> {
    let mut columns = vec![0; starts.len().saturating_sub(1)];
    for review in reviews {
        let after = starts.partition_point(|start| *start <= review.posted);
        if let Some(n) = after.checked_sub(1).and_then(|i| columns.get_mut(i)) {
            *n += 1;
        }
    }
    columns
}

/// Reasons of one bad review, as indexes of `patterns`. `picked` holds codes
/// chosen by hand, which replace the guess. Codes of removed reasons are ignored.
pub fn reasons_of(
    body: &str,
    picked: Option<&[String]>,
    codes: &[&str],
    patterns: &[Regex],
) -> Vec<usize> {
    match picked {
        Some(picked) => (0..codes.len())
            .filter(|&i| picked.iter().any(|code| code == codes[i]))
            .collect(),
        None => (0..patterns.len()).filter(|&i| patterns[i].is_match(body)).collect(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReasonCount {
    pub name: String,
    pub count: u32,
    /// Null when no review is left to quote.
    pub quote: Option<String>,
}

/// Counts the reasons of bad reviews, most frequent first. `reviews` holds the
/// text and the reasons of each review, newest first. "Other", for reviews
/// without a reason, is last and only there when needed.
pub fn count_reasons(
    reviews: &[(&str, Vec<usize>)],
    names: &[&str],
    patterns: &[Regex],
) -> Vec<ReasonCount> {
    // The index after the last reason means "Other".
    let has = |reasons: &[usize], i: usize| {
        if i == names.len() { reasons.is_empty() } else { reasons.contains(&i) }
    };
    let mut counts: Vec<(usize, u32)> = (0..=names.len())
        .map(|i| (i, reviews.iter().filter(|(_, r)| has(r, i)).count() as u32))
        .filter(|(_, count)| *count > 0)
        .collect();
    counts.sort_by_key(|&(i, count)| (i == names.len(), std::cmp::Reverse(count)));

    let mut quoted: HashSet<usize> = HashSet::new();
    counts
        .into_iter()
        .map(|(i, count)| {
            let found = reviews.iter().enumerate().find_map(|(k, (body, reasons))| {
                if quoted.contains(&k) || !has(reasons, i) {
                    return None;
                }
                Some((k, quote(body, patterns.get(i))?))
            });
            if let Some((k, _)) = &found {
                quoted.insert(*k);
            }
            ReasonCount {
                name: names.get(i).copied().unwrap_or("Other").to_owned(),
                count,
                quote: found.map(|(_, quote)| quote),
            }
        })
        .collect()
}

/// The first sentence that matches, or else the first sentence.
fn quote(body: &str, pattern: Option<&Regex>) -> Option<String> {
    let mut sentences = Vec::new();
    let mut start = 0;
    let mut chars = body.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        let next = chars.peek().map(|(_, c)| *c);
        // A dot inside "2.5" or "shop.com" does not end a sentence.
        let ends = c == '\n' || ".!?…".contains(c) && next.is_none_or(char::is_whitespace);
        if ends || next.is_none() {
            let end = i + c.len_utf8();
            sentences.push(body[start..end].trim());
            start = end;
        }
    }
    sentences.retain(|s| s.contains(char::is_alphanumeric));
    let matching = pattern.and_then(|p| sentences.iter().find(|s| p.is_match(s)));
    matching.or(sentences.first()).map(|s| (*s).to_owned())
}
