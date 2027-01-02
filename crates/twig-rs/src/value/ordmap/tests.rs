//! Unit tests for `OrdMap`: every operation, borrowed lookup, collisions, growth.

use super::table::EMPTY;
use super::*;
use crate::value::key::KeyRef;
use std::hash::{BuildHasher, Hasher};

/// A hasher that maps every key to the same hash (worst-case collisions).
#[derive(Clone, Default)]
pub(super) struct ConstState(pub u64);

pub(super) struct ConstHasher(u64);

impl Hasher for ConstHasher {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, _: &[u8]) {}
}

impl BuildHasher for ConstState {
    type Hasher = ConstHasher;
    fn build_hasher(&self) -> ConstHasher {
        ConstHasher(self.0)
    }
}

pub(super) type Map = OrdMap<i64, FoldState>;
pub(super) type Colliding = OrdMap<i64, ConstState>;

pub(super) fn k(s: &str) -> Key {
    Key::from(s)
}

/// Checks the structural invariants: every entry is reachable through its own hash, the table
/// holds exactly the entry indexes once, and the load factor stays at or below 0.7.
pub(super) fn check<S: BuildHasher>(m: &OrdMap<i64, S>) {
    for (i, e) in m.entries.iter().enumerate() {
        assert_eq!(e.hash, m.hash_of(&e.key), "stored hash of entry {i}");
        assert_eq!(m.get_index_of(&e.key), Some(i), "entry {i} reachable");
    }
    if m.entries.is_empty() {
        return;
    }
    let slots = m.table.slots();
    assert!(slots.len().is_power_of_two());
    let mut seen: Vec<u32> = slots.iter().copied().filter(|&s| s != EMPTY).collect();
    assert!(seen.len() * 10 <= slots.len() * 7, "load factor");
    seen.sort_unstable();
    let want: Vec<u32> = (0..m.entries.len() as u32).collect();
    assert_eq!(seen, want, "table holds each index exactly once");
}

fn filled(n: i64) -> Map {
    let mut m = Map::default();
    for i in 0..n {
        m.insert(Key::Int(i), i * 10);
    }
    m
}

#[test]
fn empty_map_does_not_allocate_and_answers() {
    let m = Map::default();
    assert!(m.is_empty());
    assert_eq!(m.len(), 0);
    assert_eq!(m.entries.capacity(), 0);
    assert_eq!(m.table.slot_count(), 0);
    assert_eq!(m.get(&Key::Int(1)), None);
    assert_eq!(m.first(), None);
    assert_eq!(m.last(), None);
    assert_eq!(m.get_index(0), None);
    assert_eq!(m.get_index_of(&Key::Int(1)), None);
    assert!(!m.contains_key(&k("x")));
    let mut m = m;
    assert_eq!(m.shift_remove(&Key::Int(1)), None);
    m.truncate(3);
    m.retain(|_, _| true);
    assert_eq!(m.iter().count(), 0);
}

#[test]
fn insert_get_replace_keeps_position() {
    let mut m = Map::default();
    assert_eq!(m.insert(k("a"), 1), None);
    assert_eq!(m.insert(k("b"), 2), None);
    assert_eq!(m.insert(k("a"), 3), Some(1));
    assert_eq!(m.len(), 2);
    assert_eq!(m.get(&k("a")), Some(&3));
    assert_eq!(m.get_index_of(&k("a")), Some(0));
    assert_eq!(m.get_index_of(&k("b")), Some(1));
    assert_eq!(m.get(&k("zz")), None);
    if let Some(v) = m.get_mut(&k("b")) {
        *v = 20;
    }
    assert_eq!(m.get(&k("b")), Some(&20));
    assert!(m.get_mut(&k("zz")).is_none());
    assert!(m.contains_key(&k("a")));
    check(&m);
}

#[test]
fn int_and_string_keys_are_distinct() {
    let mut m = Map::default();
    m.insert(Key::Int(5), 1);
    m.insert(Key::Str("5x".into()), 2);
    m.insert(Key::Str("".into()), 3);
    m.insert(Key::Int(0), 4);
    assert_eq!(m.len(), 4);
    assert_eq!(m.get(&Key::Int(5)), Some(&1));
    assert_eq!(m.get(&Key::Str("".into())), Some(&3));
    assert_eq!(m.get(&Key::Int(0)), Some(&4));
}

#[test]
fn borrowed_lookup_matches_owned_lookup() {
    let mut m = Map::default();
    m.insert(Key::Int(7), 1);
    m.insert(k("name"), 2);
    m.insert(k("07"), 3);
    assert_eq!(m.get(&KeyRef::normalized("7")), Some(&1));
    assert_eq!(m.get(&KeyRef::normalized("name")), Some(&2));
    assert_eq!(m.get(&KeyRef::normalized("07")), Some(&3));
    assert_eq!(m.get(&KeyRef::normalized("nope")), None);
    assert_eq!(m.get_index_of(&KeyRef::Str("name")), Some(1));
    assert!(m.contains_key(&KeyRef::Int(7)));
    assert!(!m.contains_key(&KeyRef::Int(8)));
    if let Some(v) = m.get_mut(&KeyRef::Str("name")) {
        *v = 9;
    }
    assert_eq!(m.shift_remove(&KeyRef::Str("name")), Some(9));
    assert_eq!(m.get_index_of(&KeyRef::Str("07")), Some(1));
    check(&m);
    // Key and KeyRef hash identically for every variant.
    let s = FoldState::default();
    assert_eq!(s.hash_one(Key::Int(-3)), s.hash_one(KeyRef::Int(-3)));
    assert_eq!(s.hash_one(k("abc")), s.hash_one(KeyRef::Str("abc")));
}

#[test]
fn positional_access() {
    let mut m = filled(5);
    assert_eq!(m.first(), Some((&Key::Int(0), &0)));
    assert_eq!(m.last(), Some((&Key::Int(4), &40)));
    assert_eq!(m.get_index(2), Some((&Key::Int(2), &20)));
    assert_eq!(m.get_index(5), None);
    if let Some((key, v)) = m.get_index_mut(1) {
        assert_eq!(key, &Key::Int(1));
        *v = -1;
    }
    assert_eq!(m.get(&Key::Int(1)), Some(&-1));
    assert!(m.get_index_mut(9).is_none());
}

#[test]
fn iterators_agree_and_are_double_ended() {
    let m = filled(4);
    let keys: Vec<_> = m.keys().cloned().collect();
    assert_eq!(keys, (0..4).map(Key::Int).collect::<Vec<_>>());
    assert_eq!(m.values().copied().collect::<Vec<_>>(), [0, 10, 20, 30]);
    assert_eq!(m.iter().len(), 4);
    assert_eq!(m.iter().next_back(), Some((&Key::Int(3), &30)));
    assert_eq!(m.keys().next_back(), Some(&Key::Int(3)));
    assert_eq!(
        m.values().rev().copied().collect::<Vec<_>>(),
        [30, 20, 10, 0]
    );
    assert_eq!(
        m.clone().into_values().rev().collect::<Vec<_>>(),
        [30, 20, 10, 0]
    );
    let pairs: Vec<_> = m.clone().into_iter().collect();
    assert_eq!(pairs.len(), 4);
    assert_eq!(pairs.first(), Some(&(Key::Int(0), 0)));
    assert_eq!(m.clone().into_iter().next_back(), Some((Key::Int(3), 30)));
    assert_eq!(m.clone().into_iter().len(), 4);
    assert_eq!(m.clone().into_values().len(), 4);
    assert_eq!(m.iter().size_hint(), (4, Some(4)));
}

#[test]
fn shift_remove_keeps_order_and_lookups() {
    let mut m = filled(10);
    assert_eq!(m.shift_remove(&Key::Int(3)), Some(30));
    assert_eq!(m.shift_remove(&Key::Int(3)), None);
    assert_eq!(m.len(), 9);
    assert_eq!(m.get_index_of(&Key::Int(4)), Some(3));
    assert_eq!(m.get_index_of(&Key::Int(9)), Some(8));
    assert_eq!(m.shift_remove(&Key::Int(0)), Some(0));
    assert_eq!(m.shift_remove(&Key::Int(9)), Some(90));
    let keys: Vec<i64> = m
        .keys()
        .filter_map(|k| if let Key::Int(i) = k { Some(*i) } else { None })
        .collect();
    assert_eq!(keys, [1, 2, 4, 5, 6, 7, 8]);
    check(&m);
    for i in [1, 2, 4, 5, 6, 7, 8] {
        assert_eq!(m.shift_remove(&Key::Int(i)), Some(i * 10));
        check(&m);
    }
    assert!(m.is_empty());
    m.insert(Key::Int(1), 5);
    assert_eq!(m.get(&Key::Int(1)), Some(&5));
    check(&m);
}

#[test]
fn truncate_and_retain() {
    let mut m = filled(20);
    m.truncate(50);
    assert_eq!(m.len(), 20);
    m.truncate(12);
    assert_eq!(m.len(), 12);
    assert_eq!(m.get(&Key::Int(12)), None);
    assert_eq!(m.get(&Key::Int(11)), Some(&110));
    check(&m);
    m.retain(|key, v| {
        *v += 1;
        matches!(key, Key::Int(i) if i % 3 == 0)
    });
    let got: Vec<_> = m.iter().map(|(k, v)| (k.clone(), *v)).collect();
    assert_eq!(
        got,
        [(0, 1), (3, 31), (6, 61), (9, 91)].map(|(a, b)| (Key::Int(a), b))
    );
    check(&m);
    m.retain(|_, _| true);
    assert_eq!(m.len(), 4);
    m.truncate(0);
    assert!(m.is_empty());
    check(&m);
    m.insert(k("again"), 1);
    check(&m);
}

#[test]
fn growth_across_the_load_factor_boundary() {
    let mut m = Map::default();
    let mut last_slots = 0;
    let mut grew = 0;
    for i in 0..300i64 {
        m.insert(Key::Int(i), i);
        check(&m);
        if m.table.slot_count() != last_slots {
            grew += 1;
            last_slots = m.table.slot_count();
        }
    }
    assert!(
        grew >= 6,
        "table must have grown several times, grew {grew}"
    );
    for i in 0..300i64 {
        assert_eq!(m.get(&Key::Int(i)), Some(&i));
    }
    // Exactly at the boundary: 4 slots hold 2 entries (2*10 <= 28), the 3rd triggers growth.
    let mut m = Map::default();
    m.insert(Key::Int(0), 0);
    assert_eq!(m.table.slot_count(), 4);
    m.insert(Key::Int(1), 0);
    assert_eq!(m.table.slot_count(), 4);
    m.insert(Key::Int(2), 0);
    assert_eq!(m.table.slot_count(), 8);
}

#[test]
fn with_capacity_avoids_growth() {
    let mut m = Map::with_capacity_and_hasher(100, FoldState::default());
    let slots = m.table.slot_count();
    let cap = m.entries.capacity();
    assert!(cap >= 100);
    for i in 0..100i64 {
        m.insert(Key::Int(i), i);
    }
    assert_eq!(m.table.slot_count(), slots);
    assert_eq!(m.entries.capacity(), cap);
    check(&m);
}

#[test]
fn full_collisions_still_behave() {
    for hash in [0, u64::MAX, 3] {
        let mut m = Colliding::with_capacity_and_hasher(0, ConstState(hash));
        for i in 0..40i64 {
            m.insert(Key::Int(i), i);
        }
        m.insert(k("s"), -1);
        check(&m);
        for i in 0..40i64 {
            assert_eq!(m.get(&Key::Int(i)), Some(&i));
        }
        assert_eq!(m.get(&KeyRef::Str("s")), Some(&-1));
        assert_eq!(m.get(&Key::Int(99)), None);
        for i in (0..40i64).step_by(3) {
            assert_eq!(m.shift_remove(&Key::Int(i)), Some(i));
            check(&m);
        }
        m.truncate(20);
        check(&m);
        m.retain(|key, _| matches!(key, Key::Int(i) if i % 2 == 0));
        check(&m);
        assert!(
            m.iter()
                .all(|(key, _)| matches!(key, Key::Int(i) if i % 2 == 0))
        );
    }
}

#[test]
fn clone_is_independent_and_keeps_the_table() {
    let mut a = filled(30);
    let b = a.clone();
    assert_eq!(a.table.slots(), b.table.slots());
    a.shift_remove(&Key::Int(0));
    a.insert(k("new"), 1);
    a.truncate(5);
    check(&a);
    check(&b);
    assert_eq!(b.len(), 30);
    assert_eq!(b.get(&Key::Int(0)), Some(&0));
    assert_eq!(b.get(&k("new")), None);
}

#[test]
fn debug_prints_like_a_map() {
    let mut m = Map::default();
    m.insert(Key::Int(1), 2);
    m.insert(k("a"), 3);
    assert_eq!(format!("{m:?}"), "{Int(1): 2, Str(\"a\"): 3}");
}
