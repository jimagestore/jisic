//! Step 2: turn merchant data into business numbers.

use std::collections::BTreeMap;

use super::event::{Event, IdSet, Kind};
use super::merchant::{self, Merchant};
use super::plans::{Change, Cycle, Plans};
use super::stats::{ChangeKind, PlanChange, Stats};

pub fn analyze(events: &[Event], plans: &Plans, excluded: &IdSet) -> Stats {
    let (counts, merchants) = merchant::build(events, plans, excluded);
    let mut stats = Stats {
        installs: counts.installs,
        uninstalls: counts.uninstalls,
        store_closed: counts.store_closed,
        store_reopened: counts.store_reopened,
        one_time: counts.one_time,
        one_time_by_pack: counts.one_time_by_pack,
        new_sub: vec![0; plans.subs.len()],
        lost_sub: vec![0; plans.subs.len()],
        ..Default::default()
    };
    let mut changes: BTreeMap<(u16, u16), (ChangeKind, u32)> = BTreeMap::new();

    for m in merchants.values() {
        match m.install_diff() {
            d if d > 0 => stats.merchants_gained += 1,
            d if d < 0 => {
                stats.merchants_lost += 1;
                if m.first_install_kind == Some(Kind::Uninstall) {
                    stats.old_uninstalls += 1;
                }
            }
            _ => {}
        }
        count_subs(m, plans, &mut stats, &mut changes);
    }

    stats.sub_growth = stats
        .new_sub
        .iter()
        .zip(&stats.lost_sub)
        .map(|(new, lost)| new - lost)
        .collect();
    stats.plan_changes = changes
        .into_iter()
        .map(|((from, to), (kind, merchants))| PlanChange {
            from,
            to,
            kind,
            merchants,
        })
        .collect();
    stats
        .plan_changes
        .sort_by_key(|c| (c.kind, std::cmp::Reverse(c.merchants)));
    if stats.installs > 0 {
        let installs = f64::from(stats.installs);
        let real = f64::from(stats.uninstalls) - f64::from(stats.old_uninstalls);
        stats.total_churn_rate = f64::from(stats.uninstalls) / installs * 100.0;
        stats.churn_rate = real / installs * 100.0;
        let paid = f64::from(stats.one_time) + f64::from(stats.new_sub.iter().sum::<i32>());
        stats.paid_rate = paid / installs * 100.0;
    }
    stats
}

fn add(counts: &mut [i32], plan: Option<u16>) {
    // A charge name that matches no plan has no slot; it shows up as a warning.
    if let Some(n) = plan.and_then(|p| counts.get_mut(usize::from(p))) {
        *n += 1;
    }
}

fn count_subs(
    m: &Merchant,
    plans: &Plans,
    stats: &mut Stats,
    changes: &mut BTreeMap<(u16, u16), (ChangeKind, u32)>,
) {
    let mut ended = m.subs.iter().filter(|s| s.1 < 0).map(|s| s.2);
    let mut started = m.subs.iter().filter(|s| s.1 > 0).map(|s| s.2);

    // Clean data has at most one ended and one started subscription per merchant.
    if let (Some(from), None, Some(to), None) =
        (ended.next(), ended.next(), started.next(), started.next())
    {
        if m.has_uninstall() {
            // Left and came back: a lost sub and a new sub, not a plan switch.
            add(&mut stats.lost_sub, Some(from));
            add(&mut stats.new_sub, Some(to));
        } else if from != to {
            count_change(from, to, plans, stats, changes);
        }
        return;
    }

    match i64::from(m.sub_on) - i64::from(m.sub_off) {
        d if d > 0 => add(&mut stats.new_sub, m.last_on_plan),
        d if d < 0 => add(&mut stats.lost_sub, m.first_off_plan),
        _ => {}
    }
}

fn count_change(
    from: u16,
    to: u16,
    plans: &Plans,
    stats: &mut Stats,
    changes: &mut BTreeMap<(u16, u16), (ChangeKind, u32)>,
) {
    let (Some(a), Some(b)) = (
        plans.subs.get(usize::from(from)),
        plans.subs.get(usize::from(to)),
    ) else {
        return;
    };
    let kind = if a.code == b.code {
        ChangeKind::Cycle
    } else {
        match plans.change[usize::from(from)][usize::from(to)] {
            Change::Upgrade => {
                stats.upgrades += 1;
                ChangeKind::Upgrade
            }
            Change::Downgrade => {
                stats.downgrades += 1;
                ChangeKind::Downgrade
            }
            Change::SamePrice => {
                stats.same_price_switches += 1;
                ChangeKind::SamePrice
            }
        }
    };
    match (a.cycle, b.cycle) {
        (Cycle::Monthly, Cycle::Yearly) => stats.monthly_to_yearly += 1,
        (Cycle::Yearly, Cycle::Monthly) => stats.yearly_to_monthly += 1,
        _ => {}
    }
    changes.entry((from, to)).or_insert((kind, 0)).1 += 1;
}
