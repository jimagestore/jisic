//! Step 1: walk the events of an interval, count them and build merchant data.

use super::event::{Event, IdMap, IdSet, Kind};
use super::plans::Plans;

#[derive(Debug, Default)]
pub struct Merchant {
    pub installed: u32,
    pub uninstalled: u32,
    pub closed: u32,
    pub reopened: u32,
    pub first_install_kind: Option<Kind>,
    pub sub_on: u32,
    pub sub_off: u32,
    /// Plan of the last `SubOn` event.
    pub last_on_plan: Option<u16>,
    /// Plan of the first `SubOff` event.
    pub first_off_plan: Option<u16>,
    /// (subscription, total delta, plan)
    pub subs: Vec<(u32, i32, u16)>,
}

impl Merchant {
    pub fn install_diff(&self) -> i64 {
        i64::from(self.installed) + i64::from(self.reopened)
            - i64::from(self.uninstalled)
            - i64::from(self.closed)
    }

    pub fn has_uninstall(&self) -> bool {
        self.uninstalled > 0
    }
}

#[derive(Debug, Default)]
pub struct EventCounts {
    pub installs: u32,
    pub uninstalls: u32,
    pub store_closed: u32,
    pub store_reopened: u32,
    pub one_time: u32,
    pub one_time_by_pack: Vec<u32>,
}

pub fn build(events: &[Event], plans: &Plans, excluded: &IdSet) -> (EventCounts, IdMap<Merchant>) {
    let mut counts = EventCounts {
        one_time_by_pack: vec![0; plans.packs.len()],
        ..Default::default()
    };
    let mut merchants: IdMap<Merchant> = IdMap::default();

    for e in events {
        if excluded.contains(&e.merchant) {
            continue;
        }
        match e.kind {
            Kind::OneTime => {
                counts.one_time += 1;
                let pack = usize::from(plans.of_charge(e.charge));
                if let Some(n) = counts.one_time_by_pack.get_mut(pack) {
                    *n += 1;
                }
            }
            Kind::Install | Kind::Uninstall | Kind::StoreClosed | Kind::StoreReopened => {
                let m = merchants.entry(e.merchant).or_default();
                m.first_install_kind.get_or_insert(e.kind);
                let (total, own) = match e.kind {
                    Kind::Install => (&mut counts.installs, &mut m.installed),
                    Kind::Uninstall => (&mut counts.uninstalls, &mut m.uninstalled),
                    Kind::StoreClosed => (&mut counts.store_closed, &mut m.closed),
                    _ => (&mut counts.store_reopened, &mut m.reopened),
                };
                *total += 1;
                *own += 1;
            }
            Kind::SubOn | Kind::SubOff => {
                let plan = plans.of_charge(e.charge);
                if e.delta == 0 || plans.is_free(plan) {
                    continue;
                }
                let m = merchants.entry(e.merchant).or_default();
                if e.delta > 0 {
                    m.sub_on += 1;
                    m.last_on_plan = Some(plan);
                } else {
                    m.sub_off += 1;
                    m.first_off_plan.get_or_insert(plan);
                }
                match m.subs.iter_mut().find(|s| s.0 == e.sub) {
                    Some(s) => s.1 += i32::from(e.delta),
                    None => m.subs.push((e.sub, i32::from(e.delta), plan)),
                }
            }
        }
    }
    (counts, merchants)
}
