//! A relaxed event counter striped over cache lines, so that threads counting hits on a shared
//! cache do not bounce one cache line between cores.

use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

const STRIPES: usize = 16;

#[repr(align(64))]
struct Stripe(std::sync::atomic::AtomicU64);

pub(super) struct Counter([Stripe; STRIPES]);

static NEXT_STRIPE: AtomicUsize = AtomicUsize::new(0);

thread_local! {
    static STRIPE: usize = NEXT_STRIPE.fetch_add(1, Relaxed) % STRIPES;
}

impl Counter {
    pub(super) fn new() -> Self {
        Counter(std::array::from_fn(|_| {
            Stripe(std::sync::atomic::AtomicU64::new(0))
        }))
    }

    pub(super) fn incr(&self) {
        let i = STRIPE.try_with(|s| *s).unwrap_or(0);
        self.0[i % STRIPES].0.fetch_add(1, Relaxed);
    }

    pub(super) fn get(&self) -> u64 {
        self.0.iter().map(|s| s.0.load(Relaxed)).sum()
    }
}
