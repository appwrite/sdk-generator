//! Scalar XXH3, 64 and 128 bit, unseeded, default 192-byte secret; safe Rust, one-shot only.
//!
//! Follows the xxHash reference (BSD-2-Clause) and is verified bit for bit in `tests`;
//! see `THIRD_PARTY_NOTICES.md`.

mod long;
mod short;
#[cfg(test)]
mod tests;

pub(crate) const STRIPE_LEN: usize = 64;
const MID_SIZE_MAX: usize = 240;

pub(crate) const PRIME32_1: u64 = 0x9E37_79B1;
pub(crate) const PRIME32_2: u64 = 0x85EB_CA77;
pub(crate) const PRIME32_3: u64 = 0xC2B2_AE3D;
pub(crate) const PRIME64_1: u64 = 0x9E37_79B1_85EB_CA87;
pub(crate) const PRIME64_2: u64 = 0xC2B2_AE3D_27D4_EB4F;
pub(crate) const PRIME64_3: u64 = 0x1656_67B1_9E37_79F9;
pub(crate) const PRIME64_4: u64 = 0x85EB_CA77_C2B2_AE63;
pub(crate) const PRIME64_5: u64 = 0x27D4_EB2F_1656_67C5;

/// The default secret (`XXH3_kSecret`).
pub(crate) const SECRET: [u8; 192] = [
    0xb8, 0xfe, 0x6c, 0x39, 0x23, 0xa4, 0x4b, 0xbe, 0x7c, 0x01, 0x81, 0x2c, 0xf7, 0x21, 0xad, 0x1c,
    0xde, 0xd4, 0x6d, 0xe9, 0x83, 0x90, 0x97, 0xdb, 0x72, 0x40, 0xa4, 0xa4, 0xb7, 0xb3, 0x67, 0x1f,
    0xcb, 0x79, 0xe6, 0x4e, 0xcc, 0xc0, 0xe5, 0x78, 0x82, 0x5a, 0xd0, 0x7d, 0xcc, 0xff, 0x72, 0x21,
    0xb8, 0x08, 0x46, 0x74, 0xf7, 0x43, 0x24, 0x8e, 0xe0, 0x35, 0x90, 0xe6, 0x81, 0x3a, 0x26, 0x4c,
    0x3c, 0x28, 0x52, 0xbb, 0x91, 0xc3, 0x00, 0xcb, 0x88, 0xd0, 0x65, 0x8b, 0x1b, 0x53, 0x2e, 0xa3,
    0x71, 0x64, 0x48, 0x97, 0xa2, 0x0d, 0xf9, 0x4e, 0x38, 0x19, 0xef, 0x46, 0xa9, 0xde, 0xac, 0xd8,
    0xa8, 0xfa, 0x76, 0x3f, 0xe3, 0x9c, 0x34, 0x3f, 0xf9, 0xdc, 0xbb, 0xc7, 0xc7, 0x0b, 0x4f, 0x1d,
    0x8a, 0x51, 0xe0, 0x4b, 0xcd, 0xb4, 0x59, 0x31, 0xc8, 0x9f, 0x7e, 0xc9, 0xd9, 0x78, 0x73, 0x64,
    0xea, 0xc5, 0xac, 0x83, 0x34, 0xd3, 0xeb, 0xc3, 0xc5, 0x81, 0xa0, 0xff, 0xfa, 0x13, 0x63, 0xeb,
    0x17, 0x0d, 0xdd, 0x51, 0xb7, 0xf0, 0xda, 0x49, 0xd3, 0x16, 0x55, 0x26, 0x29, 0xd4, 0x68, 0x9e,
    0x2b, 0x16, 0xbe, 0x58, 0x7d, 0x47, 0xa1, 0xfc, 0x8f, 0xf8, 0xb8, 0xd1, 0x7a, 0xd0, 0x31, 0xce,
    0x45, 0xcb, 0x3a, 0x8f, 0x95, 0x16, 0x04, 0x28, 0xaf, 0xd7, 0xfb, 0xca, 0xbb, 0x4b, 0x40, 0x7e,
];

/// Little-endian `u64` at `i` (0 when out of range, which the callers' length checks rule out).
#[inline(always)]
pub(crate) fn rd64(b: &[u8], i: usize) -> u64 {
    b.get(i..i + 8)
        .and_then(|s| s.try_into().ok())
        .map_or(0, u64::from_le_bytes)
}

/// Little-endian `u32` at `i`, widened (0 when out of range).
#[inline(always)]
pub(crate) fn rd32(b: &[u8], i: usize) -> u64 {
    b.get(i..i + 4)
        .and_then(|s| s.try_into().ok())
        .map_or(0, |a| u64::from(u32::from_le_bytes(a)))
}

/// 64x64 -> 128 bit product, low and high half xored.
#[inline(always)]
pub(crate) fn mul_fold(a: u64, b: u64) -> u64 {
    let (lo, hi) = mul_wide(a, b);
    lo ^ hi
}

/// 64x64 -> 128 bit product as `(low, high)`.
#[inline(always)]
pub(crate) fn mul_wide(a: u64, b: u64) -> (u64, u64) {
    let p = u128::from(a).wrapping_mul(u128::from(b));
    (p as u64, (p >> 64) as u64)
}

/// `XXH3_avalanche`.
#[inline(always)]
pub(crate) fn avalanche(mut h: u64) -> u64 {
    h ^= h >> 37;
    h = h.wrapping_mul(0x1656_6791_9E37_79F9);
    h ^ (h >> 32)
}

/// `XXH64_avalanche`.
#[inline(always)]
pub(crate) fn avalanche64(mut h: u64) -> u64 {
    h ^= h >> 33;
    h = h.wrapping_mul(PRIME64_2);
    h ^= h >> 29;
    h = h.wrapping_mul(PRIME64_3);
    h ^ (h >> 32)
}

/// 16 input bytes at `i` mixed with the secret bytes at `s` (seed 0).
#[inline(always)]
pub(crate) fn mix16(input: &[u8], i: usize, s: usize) -> u64 {
    mul_fold(
        rd64(input, i) ^ rd64(&SECRET, s),
        rd64(input, i + 8) ^ rd64(&SECRET, s + 8),
    )
}

/// XXH3 64-bit hash of `input` (seed 0, default secret).
pub(crate) fn xxh3_64(input: &[u8]) -> u64 {
    match input.len() {
        0..=16 => short::h64_0_16(input),
        17..=128 => short::h64_17_128(input),
        129..=MID_SIZE_MAX => short::h64_129_240(input),
        _ => long::h64(input),
    }
}

/// XXH3 128-bit hash of `input` (seed 0, default secret).
pub(crate) fn xxh3_128(input: &[u8]) -> u128 {
    match input.len() {
        0..=16 => short::h128_0_16(input),
        17..=128 => short::h128_17_128(input),
        129..=MID_SIZE_MAX => short::h128_129_240(input),
        _ => long::h128(input),
    }
}
