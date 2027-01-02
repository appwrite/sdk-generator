//! Distribution probe: simulates the map's `hash & mask` linear-probing table for several key families
//! and bounds the average probe length (at most 2x SipHash, never above 10).

use super::fold::{Build, FoldState};
use crate::value::Key;
use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};
use std::sync::Arc;

/// Slot count the map uses for `n` entries: a power of two, load factor at most 0.7, at least 4.
fn slots_for(n: usize) -> usize {
    let mut s = 4;
    while n * 10 > s * 7 {
        s *= 2;
    }
    s
}

/// Average number of slots inspected by a successful lookup in a linear-probing table.
fn avg_probe(hashes: &[u64]) -> f64 {
    let slots = slots_for(hashes.len());
    let mask = slots - 1;
    let mut table = vec![false; slots];
    let mut total = 0usize;
    for &h in hashes {
        let mut i = h as usize & mask;
        let mut probes = 1;
        while table[i] {
            i = (i + 1) & mask;
            probes += 1;
        }
        table[i] = true;
        total += probes;
    }
    total as f64 / hashes.len() as f64
}

fn keys(family: &str, n: usize) -> Vec<Key> {
    (0..n as i64)
        .map(|i| match family {
            "short-str" => Key::Str(Arc::from(format!("k{i}"))),
            "long-str" => Key::Str(Arc::from(format!("a_rather_long_array_key_{i}"))),
            "seq-int" => Key::Int(i),
            "step4096-int" => Key::Int(i * 4096),
            "step64k-int" => Key::Int(i * 65_536),
            "neg-int" => Key::Int(-i - 1),
            _ if i % 2 == 0 => Key::Str(Arc::from(format!("item_{i}"))),
            _ => Key::Int(i * 17),
        })
        .collect()
}

fn hashes<S: BuildHasher>(state: &S, keys: &[Key]) -> Vec<u64> {
    keys.iter().map(|k| state.hash_one(k)).collect()
}

fn check<S: BuildHasher>(name: &str, state: &S) {
    let families = [
        "short-str",
        "long-str",
        "seq-int",
        "step4096-int",
        "step64k-int",
        "neg-int",
        "mixed",
    ];
    let mut bad = Vec::new();
    for family in families {
        for n in [200, 2000, 20_000] {
            let ks = keys(family, n);
            let ours = avg_probe(&hashes(state, &ks));
            let reference = avg_probe(&hashes(
                &BuildHasherDefault::<DefaultHasher>::default(),
                &ks,
            ));
            eprintln!("{name}: {family} x {n}: avg probe {ours:.3} vs SipHash {reference:.3}");
            if !(ours <= 2.0 * reference && ours <= 10.0) {
                bad.push(format!(
                    "{name}: {family} x {n}: avg probe {ours:.3} vs SipHash {reference:.3}"
                ));
            }
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

#[test]
fn wide_multiply_distributes_like_a_random_hash() {
    check("wide", &Build::<true>);
}

#[test]
fn narrow_multiply_distributes_like_a_random_hash() {
    check("narrow", &Build::<false>);
}

#[test]
fn the_state_used_by_array_distributes_like_a_random_hash() {
    check("FoldState", &FoldState::default());
}
