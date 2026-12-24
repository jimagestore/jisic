//! Rules of the counting logic, and a comparison with jisrot, the old tool.

use std::collections::HashMap;

use regex::RegexBuilder;
use serde_json::Value;

use super::*;

const SEC: i64 = 1;
const MIN: i64 = 60 * SEC;
const DAY: i64 = 24 * 60 * MIN;
const T0: i64 = prepare::EPOCH_2000 + 9000 * DAY;

/// Plan indexes: free 0/1, basic 2/3, pro 4/5, other 6/7 (monthly/yearly).
/// Charge index = plan index; charge 8 is a pack, charge 9 matches nothing.
fn plans() -> Plans {
    let subs = [("free", 0.0), ("basic", 10.0), ("pro", 30.0), ("other", 30.0)]
        .into_iter()
        .flat_map(|(code, monthly_price)| {
            [Cycle::Monthly, Cycle::Yearly].map(|cycle| Plan {
                code: code.into(),
                name: code.into(),
                cycle,
                monthly_price,
            })
        })
        .collect();
    let packs = vec![Pack {
        code: "pack".into(),
        name: "Pack".into(),
    }];
    Plans::new(subs, packs, vec![0, 1, 2, 3, 4, 5, 6, 7, 0, NO_PLAN])
}

fn raw(merchant: u32, kind: RawKind, at: i64) -> RawEvent {
    RawEvent {
        merchant,
        kind,
        at: T0 + at,
        charge: NO_CHARGE,
        sub: NO_SUB,
    }
}

/// Event of subscription `sub` on plan index `plan`.
fn sub(kind: RawKind, at: i64, sub: u32, plan: u16) -> RawEvent {
    RawEvent {
        charge: plan,
        sub,
        ..raw(1, kind, at)
    }
}

fn deltas(events: &[RawEvent]) -> Vec<i8> {
    prepare(events).iter().map(|e| e.delta).collect()
}

fn stats(events: &[RawEvent]) -> Stats {
    analyze(&prepare(events), &plans(), &IdSet::default())
}

fn sum(counts: &[i32]) -> i32 {
    counts.iter().sum()
}

use RawKind::{Install, OneTime, StoreClosed, SubActivated, SubCanceled, SubFrozen, SubUnfrozen, Uninstall};

#[test]
fn delta_follows_the_life_of_a_subscription() {
    assert_eq!(
        deltas(&[
            sub(SubActivated, 0, 1, 2),
            sub(SubFrozen, DAY, 1, 2),
            sub(SubUnfrozen, 2 * DAY, 1, 2),
            sub(SubCanceled, 3 * DAY, 1, 2),
        ]),
        [1, -1, 1, -1]
    );
    // Already stopped by the freeze.
    assert_eq!(
        deltas(&[sub(SubFrozen, 0, 1, 2), sub(SubCanceled, DAY, 1, 2)]),
        [-1, 0]
    );
    // Canceled is final, even when the store closes and reopens later.
    assert_eq!(
        deltas(&[
            sub(SubActivated, 0, 1, 2),
            sub(SubCanceled, DAY, 1, 2),
            sub(SubFrozen, 9 * DAY, 1, 2),
            sub(SubUnfrozen, 10 * DAY, 1, 2),
        ]),
        [1, -1, 0, 0]
    );
    // Same second, given in the wrong order.
    assert_eq!(
        deltas(&[sub(SubCanceled, 0, 1, 2), sub(SubActivated, 0, 1, 2)]),
        [1, -1]
    );
    // Shopify may send the same thing twice.
    assert_eq!(
        deltas(&[sub(SubActivated, 0, 1, 2), sub(SubActivated, MIN, 1, 2)]),
        [1, 0]
    );
    // History not loaded yet: the subscription was running before.
    assert_eq!(deltas(&[sub(SubCanceled, 0, 1, 2)]), [-1]);
}

#[test]
fn input_order_does_not_matter() {
    let mut events = vec![
        sub(SubActivated, 0, 1, 2),
        sub(SubFrozen, DAY, 1, 2),
        sub(SubCanceled, 2 * DAY, 1, 2),
    ];
    let expected = prepare(&events);
    events.reverse();
    assert_eq!(prepare(&events), expected);
}

#[test]
fn cancel_right_after_a_new_activation_counts_on_the_same_day() {
    let events = |gap| {
        prepare(&[
            sub(SubActivated, 0, 2, 4),
            sub(SubCanceled, gap, 1, 2),
        ])
    };
    let near = events(5 * MIN);
    assert_eq!(near[0].t, near[1].t);
    let far = events(5 * MIN + 1);
    assert_eq!(far[1].t - far[0].t, 5);
    // The cancel of the same subscription is not a switch.
    let same = prepare(&[sub(SubActivated, 0, 1, 2), sub(SubCanceled, 2 * MIN, 1, 2)]);
    assert_eq!(same[1].t - same[0].t, 2);
}

#[test]
fn plan_and_cycle_changes_are_not_new_or_lost() {
    let switch = |from, to| {
        let s = stats(&[
            sub(SubActivated, 0, 2, to),
            sub(SubCanceled, MIN, 1, from),
        ]);
        assert_eq!((sum(&s.new_sub), sum(&s.lost_sub)), (0, 0));
        s
    };
    assert_eq!(switch(2, 4).upgrades, 1);
    assert_eq!(switch(4, 2).downgrades, 1);
    assert_eq!(switch(4, 6).same_price_switches, 1);

    let cycle = switch(2, 3);
    assert_eq!((cycle.monthly_to_yearly, cycle.upgrades), (1, 0));
    assert_eq!(switch(3, 2).yearly_to_monthly, 1);

    // Both changed: counted in both groups, listed once.
    let both = switch(2, 5);
    assert_eq!((both.monthly_to_yearly, both.upgrades), (1, 1));
    assert_eq!(
        both.plan_changes,
        [PlanChange {
            from: 2,
            to: 5,
            kind: ChangeKind::Upgrade,
            merchants: 1
        }]
    );
    // A new subscription on the same plan and cycle changes nothing.
    assert_eq!(switch(2, 2).plan_changes, []);
}

#[test]
fn leaving_and_coming_back_is_lost_and_new() {
    let s = stats(&[
        sub(SubCanceled, 0, 1, 2),
        raw(1, Uninstall, MIN),
        raw(1, Install, DAY),
        sub(SubActivated, 2 * DAY, 2, 4),
    ]);
    assert_eq!((s.lost_sub[2], s.new_sub[4], s.upgrades), (1, 1, 0));
    assert_eq!((s.sub_growth[2], s.sub_growth[4]), (-1, 1));
}

#[test]
fn started_and_ended_in_the_period_counts_nothing() {
    let s = stats(&[
        sub(SubActivated, 0, 1, 2),
        sub(SubCanceled, DAY, 1, 2),
    ]);
    assert_eq!((sum(&s.new_sub), sum(&s.lost_sub)), (0, 0));
}

#[test]
fn free_plans_are_not_subscriptions() {
    assert_eq!(sum(&stats(&[sub(SubActivated, 0, 1, 0)]).new_sub), 0);
    let paid = stats(&[sub(SubActivated, 0, 2, 2), sub(SubCanceled, MIN, 1, 0)]);
    assert_eq!((paid.new_sub[2], paid.upgrades), (1, 0));
    let free = stats(&[sub(SubActivated, 0, 2, 0), sub(SubCanceled, MIN, 1, 2)]);
    assert_eq!((free.lost_sub[2], free.downgrades), (1, 0));
}

#[test]
fn installs_and_old_uninstalls() {
    let s = stats(&[
        raw(1, Install, 0),
        raw(2, Install, 0),
        raw(2, Uninstall, DAY),
        raw(3, Uninstall, 0),
        raw(4, StoreClosed, 0),
    ]);
    assert_eq!((s.installs, s.uninstalls, s.old_uninstalls), (2, 2, 1));
    assert_eq!((s.merchants_gained, s.merchants_lost), (1, 2));
    assert_eq!((s.total_churn_rate, s.churn_rate), (100.0, 50.0));
    // No install: no division by zero.
    assert_eq!(stats(&[raw(1, Uninstall, 0)]).churn_rate, 0.0);
}

#[test]
fn paid_rate_is_one_time_and_new_subs_per_install() {
    let pay = |merchant| RawEvent { merchant, charge: 8, ..raw(1, OneTime, 0) };
    let subscribe = |merchant| RawEvent { merchant, ..sub(SubActivated, 0, merchant, 2) };
    let paid = [pay(1), pay(1), subscribe(2)];
    let mut events = vec![raw(1, Install, 0), raw(2, Install, 0)];
    events.extend(paid);
    let s = stats(&events);
    assert_eq!((s.one_time, sum(&s.new_sub)), (2, 1));
    assert_eq!(s.paid_rate, 150.0);
    assert_eq!(stats(&paid).paid_rate, 0.0);
}

#[test]
fn unmatched_charges_and_excluded_merchants() {
    let events = [
        RawEvent { charge: 8, ..raw(1, OneTime, 0) },
        RawEvent { charge: 9, ..raw(1, OneTime, 0) },
        sub(SubActivated, 0, 1, 9),
    ];
    let s = stats(&events);
    assert_eq!((s.one_time, s.one_time_by_pack), (2, vec![1]));
    assert_eq!(sum(&s.new_sub), 0);

    let excluded = IdSet::from_iter([1]);
    let none = analyze(&prepare(&events), &plans(), &excluded);
    assert_eq!(none.one_time, 0);
}

#[test]
fn series_cuts_at_the_edges() {
    let events = prepare(&[raw(1, Install, 0), raw(1, Uninstall, DAY)]);
    let (a, b) = (events[0].t, events[1].t);
    let columns = series(&events, &plans(), &IdSet::default(), &[a, b, b + 1, b + 2]);
    let counts: Vec<_> = columns.iter().map(|s| (s.installs, s.uninstalls)).collect();
    assert_eq!(counts, [(1, 0), (0, 1), (0, 0)]);
    assert_eq!((columns[0].from, columns[0].to), (a, b));
    // Per merchant numbers do not add up: over both days nothing changed.
    let whole = analyze(&events, &plans(), &IdSet::default());
    assert_eq!((columns[0].merchants_gained, whole.merchants_gained), (1, 0));
}

// ---- Same numbers as jisrot ----

/// Numbers of a fixture, computed here and read from the output of jisrot.
/// The files hold made-up shops; the format is the CSV export of Shopify.
/// They leave out the one case counted differently on purpose: a plan switch
/// with an uninstall in the same period (see `leaving_and_coming_back_is_lost_and_new`).
fn compare_with_jisrot(code: &str) {
    let folder = format!("{}/tests/fixtures", env!("CARGO_MANIFEST_DIR"));
    let read = |name: &str| std::fs::read_to_string(format!("{folder}/{code}.{name}")).unwrap();
    let json = |name: &str| serde_json::from_str::<Value>(&read(name)).unwrap();
    let pricing = json("pricing.json");
    let expected = json("total_stats.json");

    let regex = |pattern: &str| {
        let mut builder = RegexBuilder::new(pattern);
        builder.case_insensitive(true).build().unwrap()
    };
    let yearly = regex("Year");
    let units = |list: &str| pricing[list].as_array().unwrap().clone();
    let plan_regexes: Vec<_> = units("subscriptions")
        .iter()
        .map(|u| regex(u["regex_pattern"].as_str().unwrap()))
        .collect();
    let subs: Vec<Plan> = units("subscriptions")
        .iter()
        .flat_map(|u| {
            [Cycle::Monthly, Cycle::Yearly].map(|cycle| Plan {
                code: u["code"].as_str().unwrap().into(),
                name: String::new(),
                cycle,
                monthly_price: u["price"].as_f64().unwrap(),
            })
        })
        .collect();

    let mut merchants: HashMap<String, u32> = HashMap::new();
    let mut charge_plan: Vec<u16> = Vec::new();
    let mut charges: HashMap<String, u16> = HashMap::new();
    let mut excluded = IdSet::default();
    let mut events = Vec::new();
    for row in csv::Reader::from_reader(read("csv").as_bytes()).deserialize() {
        let row: HashMap<String, String> = row.unwrap();
        let next = merchants.len() as u32;
        let merchant = *merchants.entry(row["Shop domain"].clone()).or_insert(next);
        if row["Shop email"].contains("magestore") {
            excluded.insert(merchant);
        }
        let (kind, delta) = match row["Event"].as_str() {
            "Installed" => (Kind::Install, 0),
            "Uninstalled" => (Kind::Uninstall, 0),
            "Store closed" => (Kind::StoreClosed, 0),
            "Store re-opened" => (Kind::StoreReopened, 0),
            "Charge activated" => (Kind::OneTime, 0),
            "Subscription charge activated" | "Subscription charge unfrozen" => (Kind::SubOn, 1),
            "Subscription charge canceled" | "Subscription charge frozen" => (Kind::SubOff, -1),
            other => panic!("Unknown event {other}"),
        };
        let name = &row["Details"];
        let (mut charge, mut sub) = (NO_CHARGE, NO_SUB);
        if delta != 0 {
            charge = *charges.entry(name.clone()).or_insert_with(|| {
                let plan = plan_regexes.iter().position(|re| re.is_match(name)).unwrap();
                charge_plan.push((plan * 2 + usize::from(yearly.is_match(name))) as u16);
                (charge_plan.len() - 1) as u16
            });
            // The export has no subscription id.
            sub = merchant * 100 + u32::from(charge);
        }
        let at = chrono::NaiveDateTime::parse_from_str(&row["Date"], "%Y-%m-%d %H:%M:%S UTC");
        events.push(Event {
            merchant,
            t: prepare::minutes_since_2000(at.unwrap().and_utc().timestamp()),
            kind,
            delta,
            charge,
            sub,
        });
    }

    let plans = Plans::new(subs, Vec::new(), charge_plan);
    let s = analyze(&events, &plans, &excluded);
    let int = |name: &str| expected[name].as_u64().unwrap() as u32;
    assert_eq!(s.installs, int("installed_count"));
    assert_eq!(s.uninstalls, int("uninstalled_count"));
    assert_eq!(s.old_uninstalls, int("old_uninstalled_count"));
    assert_eq!(s.store_closed, int("store_closed_count"));
    assert_eq!(s.store_reopened, int("store_reopened_count"));
    assert_eq!(s.one_time, int("one_time_count"));
    let rate = |name: &str| expected[name].as_f64().unwrap();
    assert!((s.churn_rate - rate("churn_rate")).abs() < 1e-9);
    assert!((s.total_churn_rate - rate("total_churn_rate")).abs() < 1e-9);
    for (ours, theirs) in [
        (&s.new_sub, "new_sub"),
        (&s.lost_sub, "canceled_sub"),
        (&s.sub_growth, "sub_growth"),
    ] {
        for (plan, count) in plans.subs.iter().zip(ours) {
            let cycle = match plan.cycle {
                Cycle::Monthly => "monthly_counts",
                Cycle::Yearly => "yearly_counts",
            };
            let count_there = &expected["sub_stats_details"][theirs][cycle][&plan.code];
            assert_eq!(
                Some(i64::from(*count)),
                count_there.as_i64(),
                "{code} {theirs} {cycle} {}",
                plan.code
            );
        }
    }
    // The fixture must exercise something.
    assert!(sum(&s.new_sub) > 0 && sum(&s.lost_sub) > 0 && s.upgrades > 0);
}

#[test]
fn same_numbers_as_jisrot_sbm() {
    compare_with_jisrot("sbm");
}

#[test]
fn same_numbers_as_jisrot_spop() {
    compare_with_jisrot("spop");
}
