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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SubState {
    Active,
    Frozen,
    Canceled,
}

/// Next state and delta. Only a change between active and not active counts,
/// so a cancel after a freeze, or the same event sent twice, is 0.
fn step(before: Option<SubState>, kind: RawKind) -> (SubState, i8) {
    let after = match kind {
        RawKind::SubFrozen => SubState::Frozen,
        RawKind::SubCanceled => SubState::Canceled,
        _ => SubState::Active,
    };
    let is_active = after == SubState::Active;
    match before {
        // Shopify still freezes and unfreezes canceled subscriptions when the
        // store closes and reopens. They do not come back to life.
        Some(SubState::Canceled) if kind != RawKind::SubActivated => (SubState::Canceled, 0),
        Some(b) if (b == SubState::Active) == is_active => (after, 0),
        // First event: older history may not be loaded yet, so assume the
        // opposite state.
        _ => (after, if is_active { 1 } else { -1 }),
    }
}

/// Takes every raw event of ONE merchant (test charges already removed) and
/// returns compact events sorted by `t`.
pub fn prepare(raw: &[RawEvent]) -> Vec<Event> {
    let mut raw = raw.to_vec();
    // Within one second, a cancel is the last thing that happens.
    raw.sort_by_key(|e| (e.at, e.kind == RawKind::SubCanceled));

    let activations: Vec<(i64, u32)> = raw
        .iter()
        .filter(|e| e.kind == RawKind::SubActivated)
        .map(|e| (e.at, e.sub))
        .collect();

    // State of each subscription, from the events seen so far.
    let mut states: IdMap<SubState> = IdMap::default();

    let mut events: Vec<Event> = raw
        .iter()
        .map(|e| {
            let kind = match e.kind {
                RawKind::Install => Kind::Install,
                RawKind::Uninstall => Kind::Uninstall,
                RawKind::StoreClosed => Kind::StoreClosed,
                RawKind::StoreReopened => Kind::StoreReopened,
                RawKind::OneTime => Kind::OneTime,
                RawKind::SubActivated | RawKind::SubUnfrozen => Kind::SubOn,
                RawKind::SubFrozen | RawKind::SubCanceled => Kind::SubOff,
            };
            let delta = if e.kind.is_sub() {
                let before = states.get(&e.sub).copied();
                let (state, delta) = step(before, e.kind);
                states.insert(e.sub, state);
                delta
            } else {
                0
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
