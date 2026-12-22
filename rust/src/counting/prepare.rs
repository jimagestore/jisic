//! Raw events of one merchant -> compact events.

use super::event::{Event, IdMap, Kind};

/// 2000-01-01 00:00:00 UTC as a Unix timestamp.
pub const EPOCH_2000: i64 = 946_684_800;
/// A cancel this close after the activation of another subscription is one plan switch.
const PAIR_WINDOW_SECS: i64 = 5 * 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RawKind {
    Install,
    Uninstall,
    StoreClosed,
    StoreReopened,
    OneTime,
    SubActivated,
    SubUnfrozen,
    SubFrozen,
    SubCanceled,
}

impl RawKind {
    /// Maps a Partner API event type. Types that are not counted return `None`.
    pub fn from_api(event_type: &str) -> Option<Self> {
        Some(match event_type {
            "RELATIONSHIP_INSTALLED" => Self::Install,
            "RELATIONSHIP_UNINSTALLED" => Self::Uninstall,
            "RELATIONSHIP_DEACTIVATED" => Self::StoreClosed,
            "RELATIONSHIP_REACTIVATED" => Self::StoreReopened,
            "ONE_TIME_CHARGE_ACTIVATED" => Self::OneTime,
            "SUBSCRIPTION_CHARGE_ACTIVATED" => Self::SubActivated,
            "SUBSCRIPTION_CHARGE_UNFROZEN" => Self::SubUnfrozen,
            "SUBSCRIPTION_CHARGE_FROZEN" => Self::SubFrozen,
            "SUBSCRIPTION_CHARGE_CANCELED" => Self::SubCanceled,
            _ => return None,
        })
    }

    pub fn is_sub(self) -> bool {
        matches!(
            self,
            Self::SubActivated | Self::SubUnfrozen | Self::SubFrozen | Self::SubCanceled
        )
    }
}

#[derive(Debug, Clone, Copy)]
pub struct RawEvent {
    pub merchant: u32,
    pub kind: RawKind,
    /// Unix timestamp in seconds.
    pub at: i64,
    pub charge: u16,
    pub sub: u32,
}

pub fn minutes_since_2000(unix_secs: i64) -> u32 {
    u32::try_from((unix_secs - EPOCH_2000).max(0) / 60).unwrap_or(u32::MAX)
}

/// Takes every raw event of ONE merchant (test charges already removed) and
/// returns compact events sorted by `t`.
pub fn prepare(raw: &[RawEvent]) -> Vec<Event> {
    let mut raw = raw.to_vec();
    raw.sort_by_key(|e| e.at);

    let activations: Vec<(i64, u32)> = raw
        .iter()
        .filter(|e| e.kind == RawKind::SubActivated)
        .map(|e| (e.at, e.sub))
        .collect();

    // Whether each subscription is running, from the events seen so far.
    let mut running: IdMap<bool> = IdMap::default();

    let mut events: Vec<Event> = raw
        .iter()
        .map(|e| {
            let (kind, turns_on) = match e.kind {
                RawKind::Install => (Kind::Install, None),
                RawKind::Uninstall => (Kind::Uninstall, None),
                RawKind::StoreClosed => (Kind::StoreClosed, None),
                RawKind::StoreReopened => (Kind::StoreReopened, None),
                RawKind::OneTime => (Kind::OneTime, None),
                RawKind::SubActivated | RawKind::SubUnfrozen => (Kind::SubOn, Some(true)),
                RawKind::SubFrozen | RawKind::SubCanceled => (Kind::SubOff, Some(false)),
            };
            let delta = match turns_on {
                None => 0,
                // Only a change of state counts, so a cancel after a freeze is 0.
                // First event of a subscription: history before it may not be
                // loaded yet, so assume the opposite state.
                Some(on) => match running.insert(e.sub, on) {
                    Some(was_on) if was_on == on => 0,
                    _ if on => 1,
                    _ => -1,
                },
            };
            let effective_at = if e.kind == RawKind::SubCanceled {
                activations
                    .iter()
                    .filter(|(at, sub)| {
                        *sub != e.sub && (0..=PAIR_WINDOW_SECS).contains(&(e.at - at))
                    })
                    .map(|(at, _)| *at)
                    .max()
                    .unwrap_or(e.at)
            } else {
                e.at
            };
            Event {
                merchant: e.merchant,
                t: minutes_since_2000(effective_at),
                kind,
                delta,
                charge: e.charge,
                sub: e.sub,
            }
        })
        .collect();
    events.sort_by_key(|e| e.t);
    events
}
