//! The open-addressing index table: linear probing over `u32` entry indexes.
//!
//! Stores no keys or hashes (the owner passes them in). Power-of-two slots, load factor <= 0.7, no
//! tombstones: deletion shifts the following cluster back.

/// Marks an unused slot. Entry indexes are therefore limited to `u32::MAX - 1`.
pub(super) const EMPTY: u32 = u32::MAX;

/// The most entries a map holds (index range of the table).
pub(super) const MAX_ENTRIES: usize = (u32::MAX - 1) as usize;

const MIN_SLOTS: usize = 4;

/// Slot indexes into the entries of an `OrdMap`.
#[derive(Debug, Clone, Default)]
pub(super) struct Table {
    slots: Vec<u32>,
}
/// A successful match or the empty slot found by a table probe.
pub(super) enum FindResult {
    /// The table slot and entry index for a matching key.
    Found { slot: usize, index: usize },
    /// The empty slot where a new entry can be recorded.
    Vacant(usize),
}

/// The smallest power of two that holds `n` entries at a load factor of at most 0.7.
fn slots_for(n: usize) -> usize {
    let want = n.min(MAX_ENTRIES).saturating_mul(10) / 7 + 1;
    want.checked_next_power_of_two()
        .unwrap_or(1 << (usize::BITS - 1))
        .max(MIN_SLOTS)
}

impl Table {
    /// A table that holds `n` entries without growing (no allocation for `0`).
    pub(super) fn with_capacity(n: usize) -> Self {
        if n == 0 {
            return Table::default();
        }
        Table {
            slots: vec![EMPTY; slots_for(n)],
        }
    }

    /// Whether one more entry fits when `len` entries exist.
    pub(super) fn has_room(&self, len: usize) -> bool {
        len.saturating_add(1).saturating_mul(10) <= self.slots.len().saturating_mul(7)
    }

    /// Resizes to hold `len + 1` entries (at least doubling) and re-inserts `hashes`, the hashes of
    /// entries `0..len` in order.
    pub(super) fn grow(&mut self, len: usize, hashes: impl Iterator<Item = u64>) {
        let doubled = self.slots.len().saturating_mul(2);
        self.rebuild(slots_for(len.saturating_add(1)).max(doubled), hashes);
    }

    /// Finds an entry or its insertion slot, growing before probing when a new entry needs room.
    pub(super) fn find_or_insert(
        &mut self,
        hash: u64,
        len: usize,
        hashes: impl Iterator<Item = u64>,
        eq: impl FnMut(usize) -> bool,
    ) -> FindResult {
        if len < MAX_ENTRIES && !self.has_room(len) {
            self.grow(len, hashes);
        }
        self.find_slot(hash, eq)
    }

    /// Re-inserts all entries into a table of the current size (after entries were removed).
    pub(super) fn refill(&mut self, hashes: impl Iterator<Item = u64>) {
        self.rebuild(self.slots.len(), hashes);
    }

    fn rebuild(&mut self, slot_count: usize, hashes: impl Iterator<Item = u64>) {
        self.slots.clear();
        self.slots.resize(slot_count, EMPTY);
        for (i, hash) in hashes.enumerate() {
            self.insert(hash, i as u32);
        }
    }

    fn mask(&self) -> usize {
        self.slots.len().wrapping_sub(1)
    }

    /// Records entry `index` for `hash`. The caller made room with [`Table::has_room`] first.
    pub(super) fn insert(&mut self, hash: u64, index: u32) {
        let mask = self.mask();
        let mut pos = hash as usize & mask;
        while self.slots.get(pos).is_some_and(|&s| s != EMPTY) {
            pos = (pos + 1) & mask;
        }
        if let Some(slot) = self.slots.get_mut(pos) {
            *slot = index;
        }
    }

    /// Records an entry at a slot already found vacant by `find_or_insert`.
    pub(super) fn insert_at(&mut self, slot: usize, index: u32) {
        if let Some(slot) = self.slots.get_mut(slot) {
            *slot = index;
        }
    }

    /// The entry index whose `eq` holds, probing from the home slot of `hash`.
    pub(super) fn find(&self, hash: u64, eq: impl FnMut(usize) -> bool) -> Option<usize> {
        match self.find_slot(hash, eq) {
            FindResult::Found { index, .. } => Some(index),
            FindResult::Vacant(_) => None,
        }
    }

    /// The match or first empty slot found by linear probing.
    fn find_slot(&self, hash: u64, mut eq: impl FnMut(usize) -> bool) -> FindResult {
        if self.slots.is_empty() {
            return FindResult::Vacant(0);
        }
        let mask = self.mask();
        let mut pos = hash as usize & mask;
        loop {
            let Some(&slot) = self.slots.get(pos) else {
                return FindResult::Vacant(pos);
            };
            if slot == EMPTY {
                return FindResult::Vacant(pos);
            }
            if eq(slot as usize) {
                return FindResult::Found {
                    slot: pos,
                    index: slot as usize,
                };
            }
            pos = (pos + 1) & mask;
        }
    }

    /// Removes the slot of entry `index` and decrements every larger index (the owner removed that
    /// entry from its vector). `hash_of` must still answer for the pre-removal layout.
    pub(super) fn remove_shifting(
        &mut self,
        hash: u64,
        index: usize,
        hash_of: impl Fn(usize) -> u64,
    ) {
        if let FindResult::Found { slot, .. } = self.find_slot(hash, |i| i == index) {
            self.backward_shift(slot, hash_of);
        }
        let index = index as u32;
        for s in self.slots.iter_mut() {
            if *s != EMPTY && *s > index {
                *s -= 1;
            }
        }
    }

    /// Empties `hole` and moves later members of its cluster back so no probe path breaks.
    fn backward_shift(&mut self, mut hole: usize, hash_of: impl Fn(usize) -> u64) {
        let mask = self.mask();
        let mut j = hole;
        loop {
            j = (j + 1) & mask;
            let Some(&s) = self.slots.get(j) else { break };
            if s == EMPTY {
                break;
            }
            let home = hash_of(s as usize) as usize & mask;
            // Moving back is allowed unless `home` lies cyclically in (hole, j].
            if (j.wrapping_sub(home) & mask) >= (j.wrapping_sub(hole) & mask) {
                if let Some(slot) = self.slots.get_mut(hole) {
                    *slot = s;
                }
                hole = j;
            }
        }
        if let Some(slot) = self.slots.get_mut(hole) {
            *slot = EMPTY;
        }
    }

    /// The slot count (power of two, or 0 before the first insert).
    #[cfg(test)]
    pub(super) fn slot_count(&self) -> usize {
        self.slots.len()
    }

    /// The raw slots, for invariant checks in tests.
    #[cfg(test)]
    pub(super) fn slots(&self) -> &[u32] {
        &self.slots
    }
}
