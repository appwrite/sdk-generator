//! Bit-exact checks against the reference implementation (vectors generated with `xxhash-rust` 0.8.21,
//! cross-checked against the PHP `xxh128` fixture of the upstream suite).

use super::{xxh3_64, xxh3_128};

/// `byte[i] = (i * 7 + 3) as u8`, the input pattern of the vectors below.
fn pattern(n: usize) -> Vec<u8> {
    (0..n)
        .map(|i| (i.wrapping_mul(7).wrapping_add(3)) as u8)
        .collect()
}

/// `(length, xxh3_64, xxh3_128)`; the lengths cross every algorithm boundary (0, 1-3, 4-8, 9-16,
/// 16/17, 128/129, 240/241, the 1024-byte block edge and several blocks).
const VECTORS: &[(usize, u64, u128)] = &[
    (0, 0x2d06800538d394c2, 0x99aa06d3014798d86001c324468d497f),
    (1, 0x13e608bc156defed, 0x22bbb76b211a39ba13e608bc156defed),
    (2, 0x1c9074b93943b86c, 0xa6b9dd53b14487221c9074b93943b86c),
    (3, 0xa9088dda485b481c, 0xce31763cbf8245a5a9088dda485b481c),
    (4, 0x6d9253b16c8b1ed3, 0x47197970590746b1788a609154b0fe20),
    (5, 0x998620e10e3a4b37, 0x5787f33cbc36d4c8d3497975144f78a7),
    (7, 0x8e8291ad89127e2e, 0xa051eefb8df8740e7af1e487627dd4bc),
    (8, 0x60539db630471163, 0xe3bc8a5f461715553cd024e3d63a1588),
    (9, 0xfeff668361d723a8, 0xc72c88247a9a56d7eafab1c7f123109f),
    (12, 0x6829454be0cc3199, 0xf7314c62630bc633381c69c9c2498dfa),
    (16, 0xb8c859b0f030b585, 0xce0b9647ab24f88460d75c5e47d40a24),
    (17, 0x714a04408e79b80f, 0xbfd327edcc2fbd12eeed7654312a26d7),
    (24, 0x2bc2a377db6c309d, 0x40ad1311a1418299aee137b13b335164),
    (31, 0xed41ac283d0674b3, 0x670ee2d79d2552f8262deca043341a5b),
    (32, 0x19ff4ee1d6ba1a55, 0x4f130f27ab6baf45d761fd22e8ad5262),
    (33, 0x3e44983ad21679c8, 0xd15b272993d9830f4193c535612ac940),
    (48, 0xacfddc85e0659691, 0x22d70cc533aac31b22d3e965a254acd3),
    (64, 0x287eb1fa9e4be2c1, 0xfed953fe6a8b2b63aa549d72c69cd267),
    (96, 0xf084e7cfbc624743, 0x2a350495986db37a0ab63bcfbc907abb),
    (100, 0xb5937857f0d78c9f, 0x2207ed96998d91f20cc97f05750182b2),
    (128, 0x67425a03650261bf, 0x1b1962a096bac78bc580008b6c92ac53),
    (129, 0xc664bf3311c6abc4, 0x293e4968c4619023bd91ce7ace4d385b),
    (160, 0xd70dea8de694b883, 0xd71519a37cb75ab60e298e02860a8fd0),
    (200, 0x746cd0025327bf5b, 0x32200a52a918beaf380142cdd5843bbd),
    (240, 0x64556dc6b462a6cf, 0xad46c1021b076bc704e0b5f034bee80b),
    (241, 0x8beadd3a8874fe17, 0xac6c3492c3d6b45d8beadd3a8874fe17),
    (255, 0xb67b6637a76e6c39, 0xd054b43eb9c37cd3b67b6637a76e6c39),
    (256, 0x3c38817f6d79c0da, 0x77f21db933350c7e3c38817f6d79c0da),
    (320, 0x44bee046b4a45d45, 0x3d82389ba0c04d3344bee046b4a45d45),
    (512, 0xf58202b8d9019d1d, 0x1af3d0367ba5a0c4f58202b8d9019d1d),
    (1023, 0xd26986a0b85dcc44, 0xdedd3c0d6bceed34d26986a0b85dcc44),
    (1024, 0x9b81661c641c72b1, 0x18bc0eaca9a336369b81661c641c72b1),
    (1025, 0x806c2072ed713576, 0xbf447251cfa98d7c806c2072ed713576),
    (2048, 0xabe604813ba62ed1, 0xf81f6e8f418d8075abe604813ba62ed1),
    (4096, 0xd7428746842be37e, 0x1546867423105cd5d7428746842be37e),
    (5000, 0x799aaddd7339581d, 0xc98ae385d09887cc799aaddd7339581d),
];

#[test]
fn matches_reference_vectors() {
    let buf = pattern(5000);
    for &(n, h64, h128) in VECTORS {
        assert_eq!(xxh3_64(&buf[..n]), h64, "xxh3_64 length {n}");
        assert_eq!(xxh3_128(&buf[..n]), h128, "xxh3_128 length {n}");
    }
}

#[test]
fn upstream_fixture_and_small_template() {
    // vendor/twig/tests/Fixtures/functions/template_from_string_error.test
    assert_eq!(
        format!("{:032x}", xxh3_128(b"{{ not a Twig template ")),
        "85e7b092afbbcd36f11981c2ef8f1569"
    );
    assert_eq!(
        format!("{:032x}", xxh3_128(b"{{ 1 + 1 }}")),
        "7315828a695cbbeefbadfe3910c8012d"
    );
}

#[test]
fn hashes_are_deterministic_and_input_sensitive() {
    let a = pattern(300);
    let mut b = a.clone();
    assert_eq!(xxh3_128(&a), xxh3_128(&b));
    b[299] ^= 1;
    assert_ne!(xxh3_128(&a), xxh3_128(&b));
    assert_ne!(xxh3_64(&a), xxh3_64(&b));
}
