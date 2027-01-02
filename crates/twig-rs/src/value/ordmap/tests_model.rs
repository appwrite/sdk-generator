//! Randomised model test: `OrdMap` against a linear-scan `Vec<(Key, i64)>` oracle.

use super::tests::{ConstState, check, k};
use super::*;
use crate::value::key::KeyRef;

/// A deterministic xorshift64* generator (no dependency, reproducible failures).
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

type Oracle = Vec<(Key, i64)>;

/// A small key space so inserts, removals and replacements collide often.
fn random_key(rng: &mut Rng, space: u64) -> Key {
    let n = rng.below(space);
    if n.is_multiple_of(2) {
        Key::Int(n as i64 / 2)
    } else {
        k(&format!("key{}", n / 2))
    }
}

fn oracle_insert(o: &mut Oracle, key: Key, v: i64) -> Option<i64> {
    match o.iter_mut().find(|(k, _)| *k == key) {
        Some((_, slot)) => Some(std::mem::replace(slot, v)),
        None => {
            o.push((key, v));
            None
        }
    }
}

fn assert_same<S: BuildHasher>(m: &OrdMap<i64, S>, o: &Oracle, space: u64, step: usize) {
    assert_eq!(m.len(), o.len(), "len at step {step}");
    assert_eq!(m.is_empty(), o.is_empty());
    let got: Vec<(Key, i64)> = m.iter().map(|(k, v)| (k.clone(), *v)).collect();
    assert_eq!(&got, o, "iteration order at step {step}");
    assert_eq!(m.first().map(|(k, v)| (k.clone(), *v)), o.first().cloned());
    assert_eq!(m.last().map(|(k, v)| (k.clone(), *v)), o.last().cloned());
    for probe in 0..space {
        let key = if probe.is_multiple_of(2) {
            Key::Int(probe as i64 / 2)
        } else {
            k(&format!("key{}", probe / 2))
        };
        let want = o.iter().position(|(k, _)| *k == key);
        assert_eq!(
            m.get_index_of(&key),
            want,
            "position of {key:?} at step {step}"
        );
        assert_eq!(m.get(&key), want.and_then(|i| o.get(i)).map(|(_, v)| v));
        let borrowed = match &key {
            Key::Int(i) => m.get_index_of(&KeyRef::Int(*i)),
            Key::Str(s) => m.get_index_of(&KeyRef::Str(s)),
        };
        assert_eq!(borrowed, want, "borrowed lookup of {key:?} at step {step}");
    }
}

fn run<S: BuildHasher + Clone>(hasher: S, seed: u64, steps: usize, space: u64) {
    let mut rng = Rng(seed);
    let mut m: OrdMap<i64, S> = OrdMap::with_capacity_and_hasher(0, hasher);
    let mut o: Oracle = Vec::new();
    let mut counter = 0i64;
    for step in 0..steps {
        match rng.below(100) {
            0..=44 => {
                let key = random_key(&mut rng, space);
                let v = rng.next() as i64;
                let got = if v % 2 == 0 {
                    m.insert(key.clone(), v)
                } else {
                    m.upsert_with(&key, || key.clone(), v)
                };
                assert_eq!(got, oracle_insert(&mut o, key, v));
            }
            45..=54 => {
                // push: a fresh integer key past everything used so far
                counter += 1;
                let key = Key::Int(1_000 + counter);
                m.push_unique(key.clone(), counter);
                assert_eq!(oracle_insert(&mut o, key, counter), None);
            }
            55..=74 => {
                let key = random_key(&mut rng, space);
                let want = o.iter().position(|(k, _)| *k == key).map(|i| o.remove(i).1);
                assert_eq!(m.shift_remove(&key), want);
            }
            75..=80 => {
                let modulus = rng.below(4) + 2;
                let rem = rng.below(modulus);
                let mut i = 0u64;
                m.retain(|_, v| {
                    i += 1;
                    *v = v.wrapping_add(1);
                    i % modulus != rem
                });
                let mut j = 0u64;
                o.retain_mut(|(_, v)| {
                    j += 1;
                    *v = v.wrapping_add(1);
                    j % modulus != rem
                });
            }
            81..=85 => {
                let len = rng.below(o.len() as u64 + 2) as usize;
                m.truncate(len);
                o.truncate(len);
            }
            86..=92 => {
                let i = rng.below(o.len() as u64 + 2) as usize;
                let v = rng.next() as i64;
                match (m.get_index_mut(i), o.get_mut(i)) {
                    (Some((mk, mv)), Some((ok, ov))) => {
                        assert_eq!(mk, &*ok);
                        *mv = v;
                        *ov = v;
                    }
                    (None, None) => {}
                    _ => panic!("get_index_mut disagrees at step {step}"),
                }
                assert_eq!(
                    m.get_index(i).map(|(k, v)| (k.clone(), *v)),
                    o.get(i).cloned()
                );
            }
            _ => {
                // clone, mutate the original, the clone must stay untouched
                let snapshot = m.clone();
                let before = o.clone();
                for _ in 0..3 {
                    let key = random_key(&mut rng, space);
                    let v = rng.next() as i64;
                    m.insert(key.clone(), v);
                    oracle_insert(&mut o, key, v);
                }
                let key = random_key(&mut rng, space);
                m.shift_remove(&key);
                if let Some(i) = o.iter().position(|(k, _)| *k == key) {
                    o.remove(i);
                }
                check(&snapshot);
                assert_same(&snapshot, &before, space, step);
            }
        }
        check(&m);
        assert_same(&m, &o, space, step);
    }
    let consumed: Vec<(Key, i64)> = m.into_iter().collect();
    assert_eq!(consumed, o);
}

#[test]
fn model_random_operations_default_hasher() {
    for seed in 1..=6u64 {
        run(
            FoldState::default(),
            seed * 0x9E37_79B9,
            1500,
            24 + seed * 10,
        );
    }
}

#[test]
fn model_random_operations_colliding_hashers() {
    run(ConstState(0), 77, 800, 30);
    run(ConstState(u64::MAX), 78, 800, 30);
    run(ConstState(5), 79, 800, 200);
}

#[test]
fn model_grows_large_then_shrinks() {
    run(FoldState::default(), 4242, 3000, 700);
}
