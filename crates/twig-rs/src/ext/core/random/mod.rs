//! `random()` and `shuffle`: PHP's Mersenne Twister streams and the Twig-level logic.

mod mt;
mod natives;

pub use mt::{MtRand, rand_range};
pub(super) use natives::register;

use crate::env::{Clock, Rng};
use std::sync::{Arc, Mutex};

/// The system clock (`(seconds, microseconds)`).
/// On `wasm32-unknown-unknown` there is no system clock (`SystemTime::now()` panics), so the
/// default reads as the epoch; hosts install a real one with `Environment::set_clock`.
pub fn system_clock() -> Clock {
    Arc::new(|| {
        #[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
        let d = std::time::Duration::ZERO;
        #[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
        let d = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default();
        (d.as_secs() as i64, i64::from(d.subsec_micros()))
    })
}

/// A deterministic `mt_srand($seed)` stream.
pub fn seeded_rng(seed: u32) -> Rng {
    let mt = Mutex::new(MtRand::new(seed));
    Arc::new(move || mt.lock().map_or(0, |mut m| m.next_u32()))
}

/// A stream seeded from the clock and the address of a fresh allocation.
pub fn system_rng() -> Rng {
    let (secs, micros) = system_clock()();
    let marker = Box::new(0u8);
    let addr = std::ptr::addr_of!(*marker) as usize as u64;
    let seed = (secs as u64) ^ ((micros as u64) << 20) ^ addr.rotate_left(17);
    seeded_rng((seed ^ (seed >> 32)) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeded_streams_repeat() {
        let (a, b) = (seeded_rng(3), seeded_rng(3));
        assert_eq!(
            (0..10).map(|_| a()).collect::<Vec<_>>(),
            (0..10).map(|_| b()).collect::<Vec<_>>()
        );
    }

    #[test]
    #[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
    fn system_sources_work() {
        let (secs, micros) = system_clock()();
        assert!(secs > 1_700_000_000 && (0..1_000_000).contains(&micros));
        let r = system_rng();
        let _ = (r(), r());
    }
}
