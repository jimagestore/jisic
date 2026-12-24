//! Compares the reviews just read with the ones we have.

use std::collections::{HashMap, HashSet};

use chrono::NaiveDate;
use serde::Serialize;
use serde_json::{Map, Value, json};

use super::RawReview;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeKind {
    /// Text, stars or reply changed. Not counted anywhere.
    Edited,
    /// Gone from the App Store.
    Archived,
    /// On the App Store again.
    Back,
}

impl ChangeKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Edited => "edited",
            Self::Archived => "archived",
            Self::Back => "back",
        }
    }
}

/// A review we have, as it was last seen.
#[derive(Debug, Clone, PartialEq)]
pub struct Known {
    pub review: RawReview,
    pub archived: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Edit {
    pub review_id: i64,
    pub kind: ChangeKind,
    /// Old values of the fields that changed.
    pub old: Option<Value>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Diff {
    /// New or changed reviews. All of them are on the App Store now.
    pub save: Vec<RawReview>,
    pub changes: Vec<Edit>,
}

/// `complete`: every page was read, so a review that was not found is gone.
/// `previous`: day of the last crawl with a complete list, `None` before the
/// first one. `posted` gives the day a review was posted.
pub fn compare(
    known: &HashMap<i64, Known>,
    found: &[RawReview],
    complete: bool,
    previous: Option<NaiveDate>,
    posted: impl Fn(&RawReview) -> NaiveDate,
) -> Diff {
    let mut diff = Diff::default();
    let mut change = |review_id, kind, old| {
        diff.changes.push(Edit {
            review_id,
            kind,
            old,
        });
    };
    for review in found {
        let Some(before) = known.get(&review.id) else {
            // Never seen, but older than the last crawl: it was hidden then.
            if previous.is_some_and(|day| posted(review) < day) {
                change(review.id, ChangeKind::Back, None);
            }
            diff.save.push(review.clone());
            continue;
        };
        let old = old_values(&before.review, review);
        if before.archived {
            change(review.id, ChangeKind::Back, old);
        } else if old.is_some() {
            change(review.id, ChangeKind::Edited, old);
        } else if before.review == *review {
            continue;
        }
        diff.save.push(review.clone());
    }
    if complete {
        let found: HashSet<i64> = found.iter().map(|r| r.id).collect();
        let mut gone: Vec<i64> = known
            .iter()
            .filter(|(id, k)| !k.archived && !found.contains(id))
            .map(|(id, _)| *id)
            .collect();
        gone.sort_unstable();
        for id in gone {
            change(id, ChangeKind::Archived, None);
        }
    }
    diff
}

/// `usage_text` is left out: the merchant does not write it.
fn old_values(old: &RawReview, new: &RawReview) -> Option<Value> {
    let fields = |r: &RawReview| {
        let reply = r.reply.as_ref();
        [
            ("stars", json!(r.stars)),
            ("date_text", json!(r.date_text)),
            ("shop_name", json!(r.shop_name)),
            ("country", json!(r.country)),
            ("body", json!(r.body)),
            ("reply_id", json!(reply.map(|r| r.id))),
            ("reply_date_text", json!(reply.map(|r| &r.date_text))),
            ("reply_body", json!(reply.map(|r| &r.body))),
        ]
    };
    let changed: Map<String, Value> = fields(old)
        .into_iter()
        .zip(fields(new))
        .filter(|(old, new)| old.1 != new.1)
        .map(|((name, value), _)| (name.to_owned(), value))
        .collect();
    (!changed.is_empty()).then_some(Value::Object(changed))
}
