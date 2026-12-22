//! Counting logic. Pure functions only: this module must not import `db`,
//! `sources`, `jobs` or `api`, does no IO and uses no regex.

pub mod analyze;
pub mod event;
pub mod merchant;
pub mod plans;
pub mod prepare;
pub mod series;
pub mod stats;

pub use analyze::analyze;
pub use event::{Event, IdMap, IdSet, Kind, NO_CHARGE, NO_SUB};
pub use plans::{Change, Cycle, NO_PLAN, Pack, Plan, Plans};
pub use prepare::{RawEvent, RawKind, prepare};
pub use series::{series, slice};
pub use stats::{ChangeKind, PlanChange, Stats};

#[cfg(test)]
mod tests;
