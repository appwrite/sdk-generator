//! Inputs above 240 bytes: 64-byte stripes into eight accumulators.

use super::{
    PRIME32_1, PRIME32_2, PRIME32_3, PRIME64_1, PRIME64_2, PRIME64_3, PRIME64_4, PRIME64_5, SECRET,
    STRIPE_LEN, avalanche, mul_fold, rd64,
};

const ACC_NB: usize = 8;
const SECRET_CONSUME_RATE: usize = 8;
const MERGE_START: usize = 11;
const LAST_ACC_START: usize = 7;
const STRIPES_PER_BLOCK: usize = (SECRET.len() - STRIPE_LEN) / SECRET_CONSUME_RATE;
const BLOCK_LEN: usize = STRIPE_LEN * STRIPES_PER_BLOCK;

type Acc = [u64; ACC_NB];

const INIT: Acc = [
    PRIME32_3, PRIME64_1, PRIME64_2, PRIME64_3, PRIME64_4, PRIME32_2, PRIME64_5, PRIME32_1,
];

/// One stripe of input at `input[i..i + 64]` against the secret at `s`.
#[inline(always)]
fn accumulate(acc: &mut Acc, input: &[u8], i: usize, s: usize) {
    for n in 0..ACC_NB {
        let data = rd64(input, i + 8 * n);
        let key = data ^ rd64(&SECRET, s + 8 * n);
        acc[n ^ 1] = acc[n ^ 1].wrapping_add(data);
        acc[n] = acc[n].wrapping_add((key & 0xFFFF_FFFF).wrapping_mul(key >> 32));
    }
}

#[inline(always)]
fn scramble(acc: &mut Acc) {
    for (n, a) in acc.iter_mut().enumerate() {
        let key = rd64(&SECRET, SECRET.len() - STRIPE_LEN + 8 * n);
        *a = (*a ^ (*a >> 47) ^ key).wrapping_mul(PRIME32_1);
    }
}

fn merge(acc: &Acc, s: usize, start: u64) -> u64 {
    let mut r = start;
    for n in 0..4 {
        r = r.wrapping_add(mul_fold(
            acc[2 * n] ^ rd64(&SECRET, s + 16 * n),
            acc[2 * n + 1] ^ rd64(&SECRET, s + 16 * n + 8),
        ));
    }
    avalanche(r)
}

fn run(input: &[u8]) -> Acc {
    let len = input.len();
    let mut acc = INIT;
    let blocks = (len - 1) / BLOCK_LEN;
    for b in 0..blocks {
        for st in 0..STRIPES_PER_BLOCK {
            accumulate(
                &mut acc,
                input,
                b * BLOCK_LEN + st * STRIPE_LEN,
                st * SECRET_CONSUME_RATE,
            );
        }
        scramble(&mut acc);
    }
    let stripes = ((len - 1) - BLOCK_LEN * blocks) / STRIPE_LEN;
    for st in 0..stripes {
        accumulate(
            &mut acc,
            input,
            blocks * BLOCK_LEN + st * STRIPE_LEN,
            st * SECRET_CONSUME_RATE,
        );
    }
    accumulate(
        &mut acc,
        input,
        len - STRIPE_LEN,
        SECRET.len() - STRIPE_LEN - LAST_ACC_START,
    );
    acc
}

pub(super) fn h64(input: &[u8]) -> u64 {
    let acc = run(input);
    merge(
        &acc,
        MERGE_START,
        (input.len() as u64).wrapping_mul(PRIME64_1),
    )
}

pub(super) fn h128(input: &[u8]) -> u128 {
    let acc = run(input);
    let len = input.len() as u64;
    let lo = merge(&acc, MERGE_START, len.wrapping_mul(PRIME64_1));
    let hi = merge(
        &acc,
        SECRET.len() - ACC_NB * 8 - MERGE_START,
        !len.wrapping_mul(PRIME64_2),
    );
    u128::from(lo) | (u128::from(hi) << 64)
}
