//! An insertion-ordered hash map keyed by [`Key`], in safe Rust (the storage of `Array`).
//!
//! Entries live in a `Vec`; an open-addressing [`table`] maps hashes to indexes. See `docs/ordmap.md`.

mod iter;
mod table;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_model;

pub use iter::{IntoIter, IntoValues, Iter, Keys, Values};

use super::Key;
use crate::hash::FoldState;
use std::fmt;
use std::hash::{BuildHasher, Hash};
use table::{FindResult, MAX_ENTRIES, Table};

/// Borrowed lookup: a type that hashes like [`Key`] and compares equal to one.
///
/// Implementors must produce the same `Hash` output as the `Key` they are equivalent to.
pub(crate) trait Equivalent {
    /// Whether `self` denotes the same key as `key`.
    fn equivalent(&self, key: &Key) -> bool;
}

impl Equivalent for Key {
    fn equivalent(&self, key: &Key) -> bool {
        self == key
    }
}

#[derive(Debug, Clone)]
struct Entry<V> {
    hash: u64,
    key: Key,
    value: V,
}

/// An insertion-ordered map from [`Key`] to `V`.
#[derive(Clone)]
pub(crate) struct OrdMap<V, S = FoldState> {
    entries: Vec<Entry<V>>,
    table: Table,
    hasher: S,
}

impl<V, S: Default + BuildHasher> Default for OrdMap<V, S> {
    fn default() -> Self {
        Self::with_capacity_and_hasher(0, S::default())
    }
}

impl<V: fmt::Debug, S: BuildHasher> fmt::Debug for OrdMap<V, S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_map().entries(self.iter()).finish()
    }
}

impl<V, S: BuildHasher> OrdMap<V, S> {
    /// An empty map with room for `n` entries (no allocation for `0`).
    pub(crate) fn with_capacity_and_hasher(n: usize, hasher: S) -> Self {
        OrdMap {
            entries: Vec::with_capacity(n.min(MAX_ENTRIES)),
            table: Table::with_capacity(n),
            hasher,
        }
    }

    fn hash_of<Q: Hash + ?Sized>(&self, q: &Q) -> u64 {
        self.hasher.hash_one(q)
    }

    /// The entry index of `q` and its hash.
    fn locate<Q: Hash + Equivalent + ?Sized>(&self, q: &Q) -> Option<(usize, u64)> {
        if self.entries.is_empty() {
            return None;
        }
        self.locate_hashed(q, self.hash_of(q))
    }

    fn locate_hashed<Q: Equivalent + ?Sized>(&self, q: &Q, hash: u64) -> Option<(usize, u64)> {
        let entries = &self.entries;
        self.table
            .find(hash, |i| {
                entries
                    .get(i)
                    .is_some_and(|e| e.hash == hash && q.equivalent(&e.key))
            })
            .map(|i| (i, hash))
    }

    /// The value for `q`.
    pub(crate) fn get<Q: Hash + Equivalent + ?Sized>(&self, q: &Q) -> Option<&V> {
        let (i, _) = self.locate(q)?;
        self.entries.get(i).map(|e| &e.value)
    }
    /// The value for `q` using a hash already computed by this map's builder.
    pub(crate) fn get_hashed<Q: Equivalent + ?Sized>(&self, q: &Q, hash: u64) -> Option<&V> {
        let (i, _) = self.locate_hashed(q, hash)?;
        self.entries.get(i).map(|e| &e.value)
    }

    /// The value for `q`, mutably.
    pub(crate) fn get_mut<Q: Hash + Equivalent + ?Sized>(&mut self, q: &Q) -> Option<&mut V> {
        let (i, _) = self.locate(q)?;
        self.entries.get_mut(i).map(|e| &mut e.value)
    }

    /// Whether `q` is present.
    pub(crate) fn contains_key<Q: Hash + Equivalent + ?Sized>(&self, q: &Q) -> bool {
        self.locate(q).is_some()
    }

    /// The position of `q` in iteration order.
    pub(crate) fn get_index_of<Q: Hash + Equivalent + ?Sized>(&self, q: &Q) -> Option<usize> {
        self.locate(q).map(|(i, _)| i)
    }

    /// Sets `key` and returns the previous value; an existing key keeps its position. When the
    /// map already holds `u32::MAX - 1` entries a new key is dropped (unreachable in practice).
    pub(crate) fn insert(&mut self, key: Key, value: V) -> Option<V> {
        let hash = self.hash_of(&key);
        if let Some((i, _)) = self.locate_hashed(&key, hash) {
            return self
                .entries
                .get_mut(i)
                .map(|e| std::mem::replace(&mut e.value, value));
        }
        let len = self.entries.len();
        if len >= MAX_ENTRIES {
            return None;
        }
        if !self.table.has_room(len) {
            self.table.grow(len, self.entries.iter().map(|e| e.hash));
        }
        self.table.insert(hash, len as u32);
        self.entries.push(Entry { hash, key, value });
        None
    }

    /// Sets the value for `query` with one hash and one table probe.
    ///
    /// `make_key` is called only when `query` is absent, allowing borrowed string keys to avoid
    /// allocating their owned representation when replacing an entry.
    pub(crate) fn upsert_with<Q, F>(&mut self, query: &Q, make_key: F, value: V) -> Option<V>
    where
        Q: Hash + Equivalent + ?Sized,
        F: FnOnce() -> Key,
    {
        let hash = self.hash_of(query);
        let len = self.entries.len();
        let entries = &self.entries;
        match self
            .table
            .find_or_insert(hash, len, entries.iter().map(|entry| entry.hash), |i| {
                entries
                    .get(i)
                    .is_some_and(|entry| entry.hash == hash && query.equivalent(&entry.key))
            }) {
            FindResult::Found { index, .. } => self
                .entries
                .get_mut(index)
                .map(|entry| std::mem::replace(&mut entry.value, value)),
            FindResult::Vacant(slot) => {
                if len >= MAX_ENTRIES {
                    return None;
                }
                let key = make_key();
                self.table.insert_at(slot, len as u32);
                self.entries.push(Entry { hash, key, value });
                None
            }
        }
    }

    /// Appends a key known to be absent without comparing keys during table probing.
    pub(crate) fn push_unique(&mut self, key: Key, value: V) {
        let len = self.entries.len();
        if len >= MAX_ENTRIES {
            return;
        }
        if !self.table.has_room(len) {
            self.table
                .grow(len, self.entries.iter().map(|entry| entry.hash));
        }
        let hash = self.hash_of(&key);
        self.table.insert(hash, len as u32);
        self.entries.push(Entry { hash, key, value });
    }

    /// Removes `q` and returns its value; the order of the remaining entries is kept.
    pub(crate) fn shift_remove<Q: Hash + Equivalent + ?Sized>(&mut self, q: &Q) -> Option<V> {
        let (i, hash) = self.locate(q)?;
        let entries = &self.entries;
        self.table
            .remove_shifting(hash, i, |j| entries.get(j).map_or(0, |e| e.hash));
        Some(self.entries.remove(i).value)
    }

    /// Drops the entries from position `len` on.
    pub(crate) fn truncate(&mut self, len: usize) {
        if len < self.entries.len() {
            self.entries.truncate(len);
            self.refill();
        }
    }

    /// Keeps the entries for which `keep` returns `true` (order preserved).
    pub(crate) fn retain(&mut self, mut keep: impl FnMut(&Key, &mut V) -> bool) {
        let before = self.entries.len();
        self.entries.retain_mut(|e| keep(&e.key, &mut e.value));
        if self.entries.len() != before {
            self.refill();
        }
    }

    fn refill(&mut self) {
        self.table.refill(self.entries.iter().map(|e| e.hash));
    }

    /// The number of entries.
    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the map has no entries.
    pub(crate) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The `i`-th entry in insertion order.
    pub(crate) fn get_index(&self, i: usize) -> Option<(&Key, &V)> {
        self.entries.get(i).map(|e| (&e.key, &e.value))
    }

    /// The `i`-th entry with a mutable value.
    pub(crate) fn get_index_mut(&mut self, i: usize) -> Option<(&Key, &mut V)> {
        self.entries.get_mut(i).map(|e| (&e.key, &mut e.value))
    }

    /// The first entry.
    pub(crate) fn first(&self) -> Option<(&Key, &V)> {
        self.entries.first().map(|e| (&e.key, &e.value))
    }

    /// The last entry.
    pub(crate) fn last(&self) -> Option<(&Key, &V)> {
        self.entries.last().map(|e| (&e.key, &e.value))
    }

    /// Iterates in insertion order.
    pub(crate) fn iter(&self) -> Iter<'_, V> {
        Iter {
            inner: self.entries.iter(),
        }
    }

    /// The keys in order.
    pub(crate) fn keys(&self) -> Keys<'_, V> {
        Keys {
            inner: self.entries.iter(),
        }
    }

    /// The values in order.
    pub(crate) fn values(&self) -> Values<'_, V> {
        Values {
            inner: self.entries.iter(),
        }
    }

    /// The values, consuming the map.
    pub(crate) fn into_values(self) -> IntoValues<V> {
        IntoValues {
            inner: self.entries.into_iter(),
        }
    }
}

impl<V, S> IntoIterator for OrdMap<V, S> {
    type Item = (Key, V);
    type IntoIter = IntoIter<V>;

    fn into_iter(self) -> IntoIter<V> {
        IntoIter {
            inner: self.entries.into_iter(),
        }
    }
}
