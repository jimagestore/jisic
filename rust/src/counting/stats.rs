//! Result of counting one interval.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeKind {
    Upgrade,
    Downgrade,
    SamePrice,
    /// Same plan, only the billing cycle changed.
    Cycle,
}

/// Merchants that moved from one plan x cycle to another.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PlanChange {
    pub from: u16,
    pub to: u16,
    pub kind: ChangeKind,
    pub merchants: u32,
}

/// `new_sub`, `lost_sub` and `sub_growth` are indexed like `Plans::subs`,
/// `one_time_by_pack` like `Plans::packs`.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Stats {
    /// Interval in minutes since 2000-01-01 UTC, `to` excluded.
    pub from: u32,
    pub to: u32,

    pub installs: u32,
    pub uninstalls: u32,
    pub old_uninstalls: u32,
    pub store_closed: u32,
    pub store_reopened: u32,
    pub one_time: u32,
    pub one_time_by_pack: Vec<u32>,
    /// (uninstalls - old uninstalls) / installs, in percent.
    pub churn_rate: f64,
    /// uninstalls / installs, in percent.
    pub total_churn_rate: f64,
    /// (one-time purchases + new subs) / installs, in percent. Can be over 100:
    /// someone who pays now may have installed before.
    pub paid_rate: f64,

    pub merchants_gained: u32,
    pub merchants_lost: u32,
    pub new_sub: Vec<i32>,
    pub lost_sub: Vec<i32>,
    pub sub_growth: Vec<i32>,
    pub upgrades: u32,
    pub downgrades: u32,
    pub same_price_switches: u32,
    pub monthly_to_yearly: u32,
    pub yearly_to_monthly: u32,
    pub plan_changes: Vec<PlanChange>,
}
