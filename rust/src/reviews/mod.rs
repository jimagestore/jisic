//! Everything computed from App Store reviews. Pure functions: nothing here
//! touches the DB, the network or the counting of events.

pub mod analyze;
pub mod diff;
pub mod prepare;
#[cfg(test)]
mod tests;

pub use analyze::{Change, Counts, ReasonCount, count, count_reasons, new_per_column};
pub use diff::{ChangeKind, Diff, Edit, Known, compare};
pub use prepare::{PostedDates, Posted, Review, StarGroup};

/// A review as the page shows it. Dates are texts such as "December 5, 2026",
/// or "Edited December 5, 2026", which hides the first date.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RawReview {
    /// Goes up with the time of posting, over the whole App Store.
    pub id: i64,
    pub stars: u8,
    pub date_text: String,
    pub shop_name: String,
    pub country: String,
    /// Can be missing.
    pub usage_text: String,
    pub body: String,
    pub reply: Option<RawReply>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct RawReply {
    pub id: i64,
    pub date_text: String,
    pub body: String,
}
