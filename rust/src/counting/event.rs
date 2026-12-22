//! Compact event kept in RAM.

use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};

/// `charge` of an event that has no charge.
pub const NO_CHARGE: u16 = u16::MAX;
/// `sub` of an event that is not about a subscription.
pub const NO_SUB: u32 = u32::MAX;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Install,
    Uninstall,
    StoreClosed,
    StoreReopened,
    OneTime,
    /// Activated or unfrozen.
    SubOn,
    /// Canceled or frozen.
    SubOff,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Event {
    /// Merchant index, assigned when loading into RAM.
    pub merchant: u32,
    /// Minutes since 2000-01-01 00:00 UTC, at the effective time.
    pub t: u32,
    pub kind: Kind,
    /// +1 / -1 / 0 for subscription events, 0 for the rest.
    pub delta: i8,
    /// Charge name index, or `NO_CHARGE`.
    pub charge: u16,
    /// Subscription index, or `NO_SUB`.
    pub sub: u32,
}

/// Fast hasher for the small integer ids used here (Fibonacci hashing).
#[derive(Default)]
pub struct IdHasher(u64);

impl Hasher for IdHasher {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.write_u32(u32::from(b));
        }
    }
    fn write_u32(&mut self, n: u32) {
        let mixed = (self.0 ^ u64::from(n)).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        self.0 = mixed ^ (mixed >> 32);
    }
}

pub type IdMap<V> = HashMap<u32, V, BuildHasherDefault<IdHasher>>;
pub type IdSet = HashSet<u32, BuildHasherDefault<IdHasher>>;
