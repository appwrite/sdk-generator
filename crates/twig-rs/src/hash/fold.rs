//! A small, fast, non-cryptographic hasher for the PHP-array map.
//!
//! Derived from the `foldhash` crate (Zlib, see `THIRD_PARTY_NOTICES.md`) but not byte-compatible: no
//! per-instance seed, fixed constants, safe Rust only. Not DoS-resistant (keys come from trusted data).
//!
//! The map indexes with the low hash bits, so they must be good: `fold_mul` xors both product halves and
//! the sponge multiplier is forced odd (`| 1`); an even one clustered integer runs 2x worse than SipHash.

use std::hash::{BuildHasher, Hasher};

const S0: u64 = 0x243f_6a88_85a3_08d3;
const S1: u64 = 0x1319_8a2e_0370_7344;
const S2: u64 = 0xa409_3822_299f_31d0;
const S3: u64 = 0x0829_fa98_ec4e_6c89;

/// Wide folded multiply: one 64x64 -> 128 bit multiplication, halves xored.
#[inline(always)]
pub(super) fn fold_mul_wide(a: u64, b: u64) -> u64 {
    let p = u128::from(a).wrapping_mul(u128::from(b));
    (p as u64) ^ ((p >> 64) as u64)
}

/// Narrow variant for targets without a cheap 64x64 -> 128 multiply (32-bit, e.g. `wasm32`):
/// the same fold built from four 32x32 -> 64 products, carries dropped (xor instead of add).
#[inline(always)]
pub(super) fn fold_mul_narrow(a: u64, b: u64) -> u64 {
    let (lx, hx) = (a as u32 as u64, a >> 32);
    let (ly, hy) = (b as u32 as u64, b >> 32);
    let ll = lx.wrapping_mul(ly);
    let lh = lx.wrapping_mul(hy);
    let hl = hx.wrapping_mul(ly);
    let hh = hx.wrapping_mul(hy);
    (hh ^ ll) ^ (hl ^ lh).rotate_right(32)
}

/// The wide form is used wherever a 128-bit product is cheap, like `foldhash` decides.
const WIDE: bool = cfg!(any(
    all(
        target_pointer_width = "64",
        not(any(target_arch = "sparc64", target_arch = "wasm64"))
    ),
    target_arch = "aarch64",
    target_arch = "x86_64",
    all(target_family = "wasm", target_feature = "wide-arithmetic"),
));

#[inline(always)]
fn ld64(b: &[u8], i: usize) -> u64 {
    b.get(i..i + 8)
        .and_then(|s| s.try_into().ok())
        .map_or(0, u64::from_le_bytes)
}

#[inline(always)]
fn ld32(b: &[u8], i: usize) -> u64 {
    b.get(i..i + 4)
        .and_then(|s| s.try_into().ok())
        .map_or(0, |a| u64::from(u32::from_le_bytes(a)))
}

/// The zero-sized `BuildHasher` of `Array`.
pub(crate) type FoldState = Build<WIDE>;

/// `BuildHasher` generic over the multiply flavour (both flavours are unit-tested on every host).
#[derive(Clone, Copy, Default, Debug)]
pub(crate) struct Build<const W: bool>;

impl<const W: bool> BuildHasher for Build<W> {
    type Hasher = Fold<W>;

    #[inline(always)]
    fn build_hasher(&self) -> Fold<W> {
        Fold {
            acc: S3,
            sponge: 0,
            sponge_len: 0,
        }
    }
}

/// The hasher: an accumulator plus a 128-bit buffer for integer writes.
pub(crate) struct Fold<const W: bool> {
    acc: u64,
    sponge: u128,
    sponge_len: u8,
}

impl<const W: bool> Fold<W> {
    #[inline(always)]
    fn mul(a: u64, b: u64) -> u64 {
        if W {
            fold_mul_wide(a, b)
        } else {
            fold_mul_narrow(a, b)
        }
    }

    #[inline(always)]
    fn num(&mut self, x: u64, bits: u8) {
        if self.sponge_len + bits > 128 {
            let (lo, hi) = (self.sponge as u64, (self.sponge >> 64) as u64);
            self.acc = Self::mul(lo ^ self.acc, hi ^ S0 | 1);
            self.sponge = u128::from(x);
            self.sponge_len = bits;
        } else {
            self.sponge |= u128::from(x) << self.sponge_len;
            self.sponge_len += bits;
        }
    }

    /// Inputs above 16 bytes: two lanes over 32-byte chunks, then the last 32 bytes (overlapping).
    #[cold]
    #[inline(never)]
    fn long(bytes: &[u8], acc: u64) -> u64 {
        let len = bytes.len();
        let mut s0 = acc;
        let mut s1 = acc.wrapping_add(S1);
        if len > 32 {
            // `chunks_exact` keeps the code free of the `as_chunks` MSRV (1.88).
            #[allow(clippy::chunks_exact_to_as_chunks)]
            for c in bytes.chunks_exact(32) {
                s0 = Self::mul(ld64(c, 0) ^ s0, ld64(c, 8) ^ S0);
                s1 = Self::mul(ld64(c, 16) ^ s1, ld64(c, 24) ^ S0);
            }
        }
        let h = len.saturating_sub(32);
        let t = len - 16;
        s0 = Self::mul(ld64(bytes, h) ^ s0, ld64(bytes, h + 8) ^ S2);
        s1 = Self::mul(ld64(bytes, t) ^ s1, ld64(bytes, t + 8) ^ S2);
        s0 ^ s1
    }
}

impl<const W: bool> Hasher for Fold<W> {
    #[inline(always)]
    fn write(&mut self, bytes: &[u8]) {
        let len = bytes.len();
        let acc = self.acc.rotate_right(len as u32);
        self.acc = if len <= 16 {
            let (mut s0, mut s1) = (acc, S1);
            if len >= 8 {
                s0 ^= ld64(bytes, 0);
                s1 ^= ld64(bytes, len - 8);
            } else if len >= 4 {
                s0 ^= ld32(bytes, 0);
                s1 ^= ld32(bytes, len - 4);
            } else if len > 0 {
                let lo = u64::from(bytes.first().copied().unwrap_or(0));
                let mid = u64::from(bytes.get(len / 2).copied().unwrap_or(0));
                let hi = u64::from(bytes.last().copied().unwrap_or(0));
                s0 ^= lo;
                s1 ^= (hi << 8) | mid;
            }
            Self::mul(s0, s1)
        } else {
            Self::long(bytes, acc)
        };
    }

    #[inline(always)]
    fn write_u8(&mut self, i: u8) {
        self.num(u64::from(i), 8);
    }

    #[inline(always)]
    fn write_u16(&mut self, i: u16) {
        self.num(u64::from(i), 16);
    }

    #[inline(always)]
    fn write_u32(&mut self, i: u32) {
        self.num(u64::from(i), 32);
    }

    #[inline(always)]
    fn write_u64(&mut self, i: u64) {
        self.num(i, 64);
    }

    #[inline(always)]
    fn write_usize(&mut self, i: usize) {
        self.num(i as u64, 64);
    }

    #[inline(always)]
    fn finish(&self) -> u64 {
        if self.sponge_len > 0 {
            Self::mul(
                self.sponge as u64 ^ self.acc,
                (self.sponge >> 64) as u64 ^ S0 | 1,
            )
        } else {
            self.acc
        }
    }
}
