//! Numbers per sub-interval, for charts.

use super::analyze::analyze;
use super::event::{Event, IdSet};
use super::plans::Plans;
use super::stats::Stats;

/// Events with `from <= t < to`. `events` must be sorted by `t`.
pub fn slice(events: &[Event], from: u32, to: u32) -> &[Event] {
    let start = events.partition_point(|e| e.t < from);
    let end = events.partition_point(|e| e.t < to);
    &events[start..end.max(start)]
}

/// `edges` are increasing times; sub-interval `i` is `[edges[i], edges[i + 1])`.
pub fn series(events: &[Event], plans: &Plans, excluded: &IdSet, edges: &[u32]) -> Vec<Stats> {
    edges
        .windows(2)
        .map(|w| Stats {
            from: w[0],
            to: w[1],
            ..analyze(slice(events, w[0], w[1]), plans, excluded)
        })
        .collect()
}
