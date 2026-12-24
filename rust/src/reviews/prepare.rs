//! From the texts of the App Store to dates and star groups.

use chrono::{NaiveDate, TimeDelta};

/// Every report splits reviews into these groups, by their latest stars.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StarGroup {
    Five,
    ThreeFour,
    OneTwo,
}

impl StarGroup {
    pub const ALL: [Self; 3] = [Self::Five, Self::ThreeFour, Self::OneTwo];

    pub fn of(stars: u8) -> Self {
        match stars {
            5 => Self::Five,
            3 | 4 => Self::ThreeFour,
            _ => Self::OneTwo,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Five => "5",
            Self::ThreeFour => "3-4",
            Self::OneTwo => "1-2",
        }
    }
}

/// What counting needs to know about a review.
#[derive(Debug, Clone, PartialEq)]
pub struct Review {
    pub id: i64,
    pub stars: u8,
    pub posted: NaiveDate,
    pub first_crawl_id: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Posted {
    pub day: NaiveDate,
    pub estimated: bool,
}

/// Reads "December 5, 2026" or "Edited December 5, 2026".
/// Returns the day, and whether it is the day of an edit.
fn parse_date(text: &str) -> Option<(NaiveDate, bool)> {
    let (edited, date) = match text.strip_prefix("Edited ") {
        Some(date) => (true, date),
        None => (false, text),
    };
    Some((NaiveDate::parse_from_str(date, "%B %d, %Y").ok()?, edited))
}

/// Finds the day a review was posted. Ids go up with time over the whole App
/// Store, so the reviews of every app help to place an edited one.
#[derive(Debug, Default)]
pub struct PostedDates {
    /// Reviews whose day is known, by id.
    known: Vec<(i64, NaiveDate)>,
}

impl PostedDates {
    /// Takes ids and date texts. Edited ones are left out.
    pub fn new<'a>(texts: impl IntoIterator<Item = (i64, &'a str)>) -> Self {
        let mut known: Vec<_> = texts
            .into_iter()
            .filter_map(|(id, text)| match parse_date(text)? {
                (day, false) => Some((id, day)),
                (_, true) => None,
            })
            .collect();
        known.sort_unstable();
        known.dedup_by_key(|(id, _)| *id);
        Self { known }
    }

    /// `None` when the text is not a date.
    pub fn posted(&self, id: i64, first_date_text: &str) -> Option<Posted> {
        let (day, edited) = parse_date(first_date_text)?;
        if !edited {
            let estimated = false;
            return Some(Posted { day, estimated });
        }
        let next = self.known.partition_point(|(other, _)| *other < id);
        let after = self.known.get(next);
        let before = next.checked_sub(1).and_then(|i| self.known.get(i));
        let guess = match (before, after) {
            (Some(a), Some(b)) => {
                let share = (id - a.0) as f64 / (b.0 - a.0).max(1) as f64;
                let days = (b.1 - a.1).num_days() as f64 * share;
                a.1 + TimeDelta::days(days.round() as i64)
            }
            (Some(one), None) | (None, Some(one)) => one.1,
            (None, None) => day,
        };
        Some(Posted {
            // Nobody edits a review before it is posted.
            day: guess.min(day),
            estimated: true,
        })
    }
}
