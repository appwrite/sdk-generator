use super::fold::{Build, FoldState};
use std::hash::{BuildHasher, Hasher};

#[test]
fn the_state_is_zero_sized() {
    assert_eq!(std::mem::size_of::<FoldState>(), 0);
}

#[test]
fn equal_input_hashes_equal_and_states_agree() {
    let a = FoldState::default();
    let b = FoldState::default();
    for s in [
        "",
        "a",
        "abc",
        "abcd",
        "12345678",
        "123456789",
        "0123456789abcdef",
        "0123456789abcdefg",
    ] {
        assert_eq!(a.hash_one(s), b.hash_one(s), "{s:?}");
    }
    assert_eq!(a.hash_one(42i64), b.hash_one(42i64));
}

#[test]
fn every_length_class_separates_neighbours() {
    // Strings of every length 0..=100 (short branches, the 16-byte edge, the 32-byte chunk loop).
    let s = FoldState::default();
    let text: String = (0..100u8).map(|i| char::from(b'a' + i % 26)).collect();
    let mut seen = std::collections::HashSet::new();
    for n in 0..=100 {
        assert!(
            seen.insert(s.hash_one(&text[..n])),
            "collision at length {n}"
        );
    }
    // A single changed byte anywhere changes the hash.
    for n in [1, 3, 4, 8, 16, 17, 32, 33, 100] {
        let mut bytes = text.as_bytes()[..n].to_vec();
        let base = s.hash_one(&bytes[..]);
        for i in 0..n {
            bytes[i] ^= 1;
            assert_ne!(s.hash_one(&bytes[..]), base, "length {n}, byte {i}");
            bytes[i] ^= 1;
        }
    }
}

#[test]
fn integer_writes_of_every_width_and_order_matter() {
    let s = FoldState::default();
    let h = |f: &dyn Fn(&mut <FoldState as BuildHasher>::Hasher)| {
        let mut st = s.build_hasher();
        f(&mut st);
        st.finish()
    };
    assert_ne!(h(&|x| x.write_u8(1)), h(&|x| x.write_u8(2)));
    assert_ne!(
        h(&|x| {
            x.write_u32(1);
            x.write_u32(2)
        }),
        h(&|x| {
            x.write_u32(2);
            x.write_u32(1)
        })
    );
    // More than 128 bits of integers flush the sponge: three u64 writes still depend on every one.
    let three = |a: u64, b: u64, c: u64| {
        h(&|x| {
            x.write_u64(a);
            x.write_u64(b);
            x.write_u64(c)
        })
    };
    assert_ne!(three(1, 2, 3), three(0, 2, 3));
    assert_ne!(three(1, 2, 3), three(1, 0, 3));
    assert_ne!(three(1, 2, 3), three(1, 2, 0));
    // Same bytes as a string versus an integer prefix do not collide trivially.
    assert_ne!(s.hash_one("a"), s.hash_one(b'a'));
}

#[test]
fn both_multiply_flavours_are_deterministic_and_differ_from_each_other_only_by_design() {
    let wide = Build::<true>.hash_one("some key");
    let narrow = Build::<false>.hash_one("some key");
    assert_eq!(wide, Build::<true>.hash_one("some key"));
    assert_eq!(narrow, Build::<false>.hash_one("some key"));
    // The narrow fold drops carries, so it is a different function (documented, not interchangeable).
    assert_ne!(wide, narrow);
}
