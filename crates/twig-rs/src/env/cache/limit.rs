/// A byte budget for the template cache (`EnvironmentOptions::template_cache_limit`).
///
/// The budget is approximate: sizes are estimated, and entries still referenced by a running
/// render outlive their eviction and temporarily exceed it. See `docs/template-cache.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CacheLimit(usize);

impl CacheLimit {
    /// A budget of `n` bytes.
    pub const fn bytes(n: usize) -> Self {
        Self(n)
    }

    /// A budget of `n` MiB (saturating).
    pub const fn mib(n: usize) -> Self {
        Self(n.saturating_mul(1024 * 1024))
    }

    /// The budget in bytes.
    pub const fn as_bytes(self) -> usize {
        self.0
    }
}

/// A snapshot of the template cache (`Environment::cache_stats`).
///
/// Without a limit only `entries` and `approx_bytes` are filled in (computed on demand); the
/// counters stay 0 so that the unlimited hit path performs no extra work.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CacheStats {
    /// Templates currently cached.
    pub entries: usize,
    /// Estimated heap bytes of the cached templates (the quantity the limit applies to).
    pub approx_bytes: usize,
    /// Lookups answered from the cache.
    pub hits: u64,
    /// Lookups that had to compile (a template compiled once for concurrent callers counts once).
    pub misses: u64,
    /// Entries removed to stay within the budget.
    pub evictions: u64,
}
