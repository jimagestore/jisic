//! Plan and pack tables. Built once from a config; counting only does lookups.

use serde::Serialize;

/// `charge_plan` of a charge name that matches no plan or pack.
pub const NO_PLAN: u16 = u16::MAX;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Cycle {
    Monthly,
    Yearly,
}

/// One plan x cycle pair.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    pub code: String,
    pub name: String,
    pub cycle: Cycle,
    pub monthly_price: f64,
}

impl Plan {
    /// A free plan is not a subscription.
    pub fn is_free(&self) -> bool {
        self.monthly_price == 0.0
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Pack {
    pub code: String,
    pub name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Upgrade,
    Downgrade,
    SamePrice,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Plans {
    pub subs: Vec<Plan>,
    pub packs: Vec<Pack>,
    /// `change[from][to]`, by monthly price.
    pub change: Vec<Vec<Change>>,
    /// Charge name index -> index in `subs` (subscription) or `packs` (one-time).
    pub charge_plan: Vec<u16>,
}

impl Plans {
    pub fn new(subs: Vec<Plan>, packs: Vec<Pack>, charge_plan: Vec<u16>) -> Self {
        let change = subs
            .iter()
            .map(|from| {
                subs.iter()
                    .map(|to| {
                        if to.monthly_price > from.monthly_price {
                            Change::Upgrade
                        } else if to.monthly_price < from.monthly_price {
                            Change::Downgrade
                        } else {
                            Change::SamePrice
                        }
                    })
                    .collect()
            })
            .collect();
        Self {
            subs,
            packs,
            change,
            charge_plan,
        }
    }

    /// Plan or pack index of a charge name, or `NO_PLAN`.
    pub fn of_charge(&self, charge: u16) -> u16 {
        self.charge_plan
            .get(usize::from(charge))
            .copied()
            .unwrap_or(NO_PLAN)
    }

    pub fn is_free(&self, plan: u16) -> bool {
        self.subs.get(usize::from(plan)).is_some_and(Plan::is_free)
    }
}
