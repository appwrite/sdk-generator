//! Inputs up to 240 bytes (seed 0, default secret).

use super::{
    PRIME32_2, PRIME64_1, PRIME64_2, PRIME64_4, SECRET, avalanche, avalanche64, mix16, mul_fold,
    mul_wide, rd32, rd64,
};

/// `XXH3_len_1to3` first-stage value shared by the 64 and 128 bit variants.
#[inline(always)]
fn combo(input: &[u8]) -> u32 {
    let c1 = u32::from(input.first().copied().unwrap_or(0));
    let c2 = u32::from(input.get(input.len() >> 1).copied().unwrap_or(0));
    let c3 = u32::from(input.last().copied().unwrap_or(0));
    (c1 << 16) | (c2 << 24) | c3 | ((input.len() as u32) << 8)
}

pub(super) fn h64_0_16(input: &[u8]) -> u64 {
    let len = input.len();
    if len > 8 {
        let flip1 = rd64(&SECRET, 24) ^ rd64(&SECRET, 32);
        let flip2 = rd64(&SECRET, 40) ^ rd64(&SECRET, 48);
        let lo = rd64(input, 0) ^ flip1;
        let hi = rd64(input, len - 8) ^ flip2;
        let acc = (len as u64)
            .wrapping_add(lo.swap_bytes())
            .wrapping_add(hi)
            .wrapping_add(mul_fold(lo, hi));
        avalanche(acc)
    } else if len >= 4 {
        let in1 = rd32(input, 0);
        let in2 = rd32(input, len - 4);
        let flip = rd64(&SECRET, 8) ^ rd64(&SECRET, 16);
        let keyed = in2.wrapping_add(in1 << 32) ^ flip;
        // XXH3_strong avalanche (`rrmxmx`).
        let mut h = keyed;
        h ^= h.rotate_left(49) ^ h.rotate_left(24);
        h = h.wrapping_mul(0x9FB2_1C65_1E98_DF25);
        h ^= (h >> 35).wrapping_add(len as u64);
        h = h.wrapping_mul(0x9FB2_1C65_1E98_DF25);
        h ^ (h >> 28)
    } else if len > 0 {
        let flip = u64::from((rd32(&SECRET, 0) ^ rd32(&SECRET, 4)) as u32);
        avalanche64(u64::from(combo(input)) ^ flip)
    } else {
        avalanche64(rd64(&SECRET, 56) ^ rd64(&SECRET, 64))
    }
}

pub(super) fn h64_17_128(input: &[u8]) -> u64 {
    let len = input.len();
    let mut acc = (len as u64).wrapping_mul(PRIME64_1);
    if len > 32 {
        if len > 64 {
            if len > 96 {
                acc = acc.wrapping_add(mix16(input, 48, 96));
                acc = acc.wrapping_add(mix16(input, len - 64, 112));
            }
            acc = acc.wrapping_add(mix16(input, 32, 64));
            acc = acc.wrapping_add(mix16(input, len - 48, 80));
        }
        acc = acc.wrapping_add(mix16(input, 16, 32));
        acc = acc.wrapping_add(mix16(input, len - 32, 48));
    }
    acc = acc.wrapping_add(mix16(input, 0, 0));
    acc = acc.wrapping_add(mix16(input, len - 16, 16));
    avalanche(acc)
}

pub(super) fn h64_129_240(input: &[u8]) -> u64 {
    let len = input.len();
    let rounds = len / 16;
    let mut acc = (len as u64).wrapping_mul(PRIME64_1);
    for i in 0..8 {
        acc = acc.wrapping_add(mix16(input, 16 * i, 16 * i));
    }
    acc = avalanche(acc);
    for i in 8..rounds {
        acc = acc.wrapping_add(mix16(input, 16 * i, 16 * (i - 8) + 3));
    }
    acc = acc.wrapping_add(mix16(input, len - 16, 136 - 17));
    avalanche(acc)
}

pub(super) fn h128_0_16(input: &[u8]) -> u128 {
    let len = input.len();
    let pack = |lo: u64, hi: u64| u128::from(lo) | (u128::from(hi) << 64);
    if len > 8 {
        let flip_lo = rd64(&SECRET, 32) ^ rd64(&SECRET, 40);
        let flip_hi = rd64(&SECRET, 48) ^ rd64(&SECRET, 56);
        let in_lo = rd64(input, 0);
        let mut in_hi = rd64(input, len - 8);
        let (mut mul_low, mut mul_high) = mul_wide(in_lo ^ in_hi ^ flip_lo, PRIME64_1);
        mul_low = mul_low.wrapping_add((len as u64 - 1) << 54);
        in_hi ^= flip_hi;
        mul_high = mul_high
            .wrapping_add(in_hi.wrapping_add((in_hi & 0xFFFF_FFFF).wrapping_mul(PRIME32_2 - 1)));
        mul_low ^= mul_high.swap_bytes();
        let (res_low, mut res_hi) = mul_wide(mul_low, PRIME64_2);
        res_hi = res_hi.wrapping_add(mul_high.wrapping_mul(PRIME64_2));
        pack(avalanche(res_low), avalanche(res_hi))
    } else if len >= 4 {
        let lo = rd32(input, 0);
        let hi = rd32(input, len - 4);
        let flip = rd64(&SECRET, 16) ^ rd64(&SECRET, 24);
        let keyed = lo.wrapping_add(hi << 32) ^ flip;
        let (mut l, mut h) = mul_wide(keyed, PRIME64_1.wrapping_add((len as u64) << 2));
        h = h.wrapping_add(l << 1);
        l ^= h >> 3;
        l ^= l >> 35;
        l = l.wrapping_mul(0x9FB2_1C65_1E98_DF25);
        l ^= l >> 28;
        pack(l, avalanche(h))
    } else if len > 0 {
        let in_lo = combo(input);
        let in_hi = in_lo.swap_bytes().rotate_left(13);
        let flip_lo = rd32(&SECRET, 0) ^ rd32(&SECRET, 4);
        let flip_hi = rd32(&SECRET, 8) ^ rd32(&SECRET, 12);
        pack(
            avalanche64(u64::from(in_lo) ^ flip_lo),
            avalanche64(u64::from(in_hi) ^ flip_hi),
        )
    } else {
        pack(
            avalanche64(rd64(&SECRET, 64) ^ rd64(&SECRET, 72)),
            avalanche64(rd64(&SECRET, 80) ^ rd64(&SECRET, 88)),
        )
    }
}

/// `XXH128_mix32B`: two 16-byte blocks of the input into the `(lo, hi)` pair.
#[inline(always)]
fn mix32(lo: &mut u64, hi: &mut u64, input: &[u8], i1: usize, i2: usize, s: usize) {
    *lo = lo.wrapping_add(mix16(input, i1, s));
    *lo ^= rd64(input, i2).wrapping_add(rd64(input, i2 + 8));
    *hi = hi.wrapping_add(mix16(input, i2, s + 16));
    *hi ^= rd64(input, i1).wrapping_add(rd64(input, i1 + 8));
}

/// Final fold of the 17..=240 byte 128-bit variants.
fn finish(lo: u64, hi: u64, len: usize) -> u128 {
    let low = avalanche(lo.wrapping_add(hi));
    let high = 0u64.wrapping_sub(avalanche(
        lo.wrapping_mul(PRIME64_1)
            .wrapping_add(hi.wrapping_mul(PRIME64_4))
            .wrapping_add((len as u64).wrapping_mul(PRIME64_2)),
    ));
    u128::from(low) | (u128::from(high) << 64)
}

pub(super) fn h128_17_128(input: &[u8]) -> u128 {
    let len = input.len();
    let mut lo = (len as u64).wrapping_mul(PRIME64_1);
    let mut hi = 0;
    if len > 32 {
        if len > 64 {
            if len > 96 {
                mix32(&mut lo, &mut hi, input, 48, len - 64, 96);
            }
            mix32(&mut lo, &mut hi, input, 32, len - 48, 64);
        }
        mix32(&mut lo, &mut hi, input, 16, len - 32, 32);
    }
    mix32(&mut lo, &mut hi, input, 0, len - 16, 0);
    finish(lo, hi, len)
}

pub(super) fn h128_129_240(input: &[u8]) -> u128 {
    let len = input.len();
    let rounds = len / 32;
    let mut lo = (len as u64).wrapping_mul(PRIME64_1);
    let mut hi = 0;
    for i in 0..4 {
        mix32(&mut lo, &mut hi, input, 32 * i, 32 * i + 16, 32 * i);
    }
    lo = avalanche(lo);
    hi = avalanche(hi);
    for i in 4..rounds {
        mix32(
            &mut lo,
            &mut hi,
            input,
            32 * i,
            32 * i + 16,
            3 + 32 * (i - 4),
        );
    }
    mix32(&mut lo, &mut hi, input, len - 16, len - 32, 136 - 17 - 16);
    finish(lo, hi, len)
}
