//! Byte-bounded cache: read-locked map, CLOCK eviction, per-key single-flight compilation.

use super::counters::Counter;
use super::limit::{CacheLimit, CacheStats};
use crate::error::Error;
use crate::runtime::Template;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock, RwLock};

/// Per-entry cost (map slot, slab slot, key) added to the template estimate.
const ENTRY_OVERHEAD: usize = 128;

struct Entry {
    key: Arc<str>,
    tpl: Arc<Template>,
    /// When the template was loaded (`auto_reload`); handed back to the freshness check.
    loaded_at: i64,
    cost: usize,
    /// Set by hits, cleared by the clock hand. Only written when it changes, so a hot entry is
    /// read-only on the hit path.
    referenced: AtomicBool,
}

#[derive(Default)]
struct Inner {
    index: HashMap<Arc<str>, usize>,
    slab: Vec<Option<Entry>>,
    free: Vec<usize>,
    hand: usize,
    bytes: usize,
}

/// A compilation in progress; `None` means it failed and waiters compile themselves.
type Flight = OnceLock<Option<Arc<Template>>>;

pub(crate) struct Bounded {
    budget: usize,
    inner: RwLock<Inner>,
    flights: Mutex<HashMap<String, Arc<Flight>>>,
    /// Whether anything was compiled since the last `clear` (see `has_loaded`).
    used: AtomicBool,
    hits: Counter,
    misses: AtomicU64,
    evictions: AtomicU64,
}

impl Bounded {
    pub(crate) fn new(limit: CacheLimit) -> Self {
        Bounded {
            budget: limit.as_bytes(),
            inner: RwLock::default(),
            flights: Mutex::new(HashMap::new()),
            used: AtomicBool::new(false),
            hits: Counter::new(),
            misses: AtomicU64::new(0),
            evictions: AtomicU64::new(0),
        }
    }

    /// Read-locked lookup; marks the entry as referenced without writing when it already is.
    fn lookup(&self, name: &str) -> Option<(Arc<Template>, i64)> {
        let inner = self.inner.read().ok()?;
        let entry = inner.slab.get(*inner.index.get(name)?)?.as_ref()?;
        if !entry.referenced.load(Relaxed) {
            entry.referenced.store(true, Relaxed);
        }
        Some((entry.tpl.clone(), entry.loaded_at))
    }

    fn hit(&self, name: &str) -> Option<Arc<Template>> {
        let (t, _) = self.lookup(name)?;
        self.hits.incr();
        Some(t)
    }

    /// Drops the entry for `name` if it still is `stale` (a newer entry loaded meanwhile stays).
    fn remove_if_same(&self, name: &str, stale: &Arc<Template>) {
        let Ok(mut inner) = self.inner.write() else {
            return;
        };
        let Some(i) = inner.index.get(name).copied() else {
            return;
        };
        let same = inner
            .slab
            .get(i)
            .and_then(Option::as_ref)
            .is_some_and(|e| Arc::ptr_eq(&e.tpl, stale));
        if same {
            inner.remove_slot(i);
        }
    }

    pub(crate) fn get_or_load(
        &self,
        name: &str,
        fresh: Option<&dyn Fn(i64) -> bool>,
        load: impl FnOnce() -> Result<(Arc<Template>, i64), Error>,
    ) -> Result<Arc<Template>, Error> {
        if let Some((t, at)) = self.lookup(name) {
            if fresh.is_none_or(|f| f(at)) {
                self.hits.incr();
                return Ok(t);
            }
            self.remove_if_same(name, &t); // stale: recompile below
        }
        let flight = {
            let mut flights = self.flights.lock().map_err(|_| poisoned())?;
            // A leader inserts before it leaves `flights`, so re-checking under the lock
            // means "no flight" implies "cached or never compiled".
            if let Some(t) = self.hit(name) {
                return Ok(t);
            }
            flights.entry(name.to_owned()).or_default().clone()
        };
        let mut load = Some(load);
        let mut led = false;
        let mut failure = None;
        let loaded = flight.get_or_init(|| {
            led = true;
            self.used.store(true, Relaxed);
            self.misses.fetch_add(1, Relaxed);
            let result = load.take().map_or_else(|| Err(poisoned()), |f| f());
            match result {
                Ok((t, at)) => {
                    self.insert(name, &t, at);
                    Some(t)
                }
                Err(e) => {
                    failure = Some(e);
                    None
                }
            }
        });
        if led {
            if let Ok(mut flights) = self.flights.lock() {
                flights.remove(name);
            }
            return match failure {
                Some(e) => Err(e),
                None => loaded.clone().ok_or_else(poisoned),
            };
        }
        // A waiter: take the leader's result, or retry alone when the leader failed (errors
        // are never shared or cached). `load` is still unused here.
        match loaded {
            Some(t) => Ok(t.clone()),
            None => {
                let (t, at) = load.take().map_or_else(|| Err(poisoned()), |f| f())?;
                self.insert(name, &t, at);
                Ok(t)
            }
        }
    }

    fn insert(&self, name: &str, tpl: &Arc<Template>, loaded_at: i64) {
        let cost = tpl.heap_bytes() + 2 * name.len() + ENTRY_OVERHEAD;
        if cost > self.budget {
            return; // larger than the whole budget: compiled and returned, never cached
        }
        let Ok(mut inner) = self.inner.write() else {
            return;
        };
        if let Some(old) = inner.index.get(name).copied() {
            inner.remove_slot(old);
        }
        let evicted = inner.make_room(cost, self.budget);
        self.evictions.fetch_add(evicted, Relaxed);
        let key: Arc<str> = Arc::from(name);
        let entry = Entry {
            key: key.clone(),
            tpl: tpl.clone(),
            loaded_at,
            cost,
            referenced: AtomicBool::new(false),
        };
        let slot = match inner.free.pop() {
            Some(i) => {
                if let Some(s) = inner.slab.get_mut(i) {
                    *s = Some(entry);
                }
                i
            }
            None => {
                inner.slab.push(Some(entry));
                inner.slab.len() - 1
            }
        };
        inner.index.insert(key, slot);
        inner.bytes += cost;
    }

    pub(crate) fn clear(&self) {
        if let Ok(mut inner) = self.inner.write() {
            *inner = Inner::default();
        }
        self.used.store(false, Relaxed);
    }

    pub(crate) fn has_loaded(&self) -> bool {
        self.used.load(Relaxed)
    }

    pub(crate) fn stats(&self) -> CacheStats {
        let (entries, approx_bytes) = self
            .inner
            .read()
            .map(|i| (i.index.len(), i.bytes))
            .unwrap_or((0, 0));
        CacheStats {
            entries,
            approx_bytes,
            hits: self.hits.get(),
            misses: self.misses.load(Relaxed),
            evictions: self.evictions.load(Relaxed),
        }
    }
}

impl Inner {
    fn remove_slot(&mut self, i: usize) {
        if let Some(entry) = self.slab.get_mut(i).and_then(Option::take) {
            self.index.remove(&entry.key);
            self.bytes -= entry.cost;
            self.free.push(i);
        }
    }

    /// Evicts with the clock hand until `cost` more bytes fit; returns the number evicted.
    fn make_room(&mut self, cost: usize, budget: usize) -> u64 {
        let mut evicted = 0;
        // Two sweeps are enough: the first clears every reference bit.
        let mut steps = 2 * self.slab.len() + 1;
        while self.bytes + cost > budget && !self.index.is_empty() && steps > 0 {
            steps -= 1;
            if self.hand >= self.slab.len() {
                self.hand = 0;
            }
            let i = self.hand;
            self.hand += 1;
            let Some(Some(entry)) = self.slab.get(i) else {
                continue;
            };
            if entry.referenced.swap(false, Relaxed) {
                continue;
            }
            self.remove_slot(i);
            evicted += 1;
        }
        evicted
    }
}

fn poisoned() -> Error {
    Error::loader("the template cache is unavailable")
}
