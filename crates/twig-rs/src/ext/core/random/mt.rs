//! PHP's `mt_rand()`: MT19937 with PHP's range reduction, so a seeded stream matches PHP.

const N: usize = 624;
const M: usize = 397;

/// Mersenne Twister seeded like `mt_srand($seed)`.
pub struct MtRand {
    state: [u32; N],
    index: usize,
}

impl MtRand {
    /// A Mersenne Twister seeded like PHP `mt_srand($seed)`.
    pub fn new(seed: u32) -> Self {
        let mut state = [0u32; N];
        state[0] = seed;
        for i in 1..N {
            let prev = state[i - 1];
            state[i] = 1_812_433_253u32
                .wrapping_mul(prev ^ (prev >> 30))
                .wrapping_add(i as u32);
        }
        Self { state, index: N }
    }

    fn reload(&mut self) {
        let twist = |m: u32, u: u32, v: u32| {
            m ^ (((u & 0x8000_0000) | (v & 0x7fff_ffff)) >> 1)
                ^ (0u32.wrapping_sub(v & 1) & 0x9908_b0df)
        };
        for i in 0..N - M {
            self.state[i] = twist(self.state[i + M], self.state[i], self.state[i + 1]);
        }
        for i in N - M..N - 1 {
            self.state[i] = twist(self.state[i + M - N], self.state[i], self.state[i + 1]);
        }
        self.state[N - 1] = twist(self.state[M - 1], self.state[N - 1], self.state[0]);
        self.index = 0;
    }

    /// `php_mt_rand()`: the next tempered 32-bit word.
    pub fn next_u32(&mut self) -> u32 {
        if self.index >= N {
            self.reload();
        }
        let mut s1 = self.state[self.index];
        self.index += 1;
        s1 ^= s1 >> 11;
        s1 ^= (s1 << 7) & 0x9d2c_5680;
        s1 ^= (s1 << 15) & 0xefc6_0000;
        s1 ^ (s1 >> 18)
    }
}

/// `php_mt_rand_range32()`: uniform in `0..=umax` drawing words from `next`.
fn range32(next: &mut dyn FnMut() -> u32, umax: u32) -> u32 {
    let mut result = next();
    if umax == u32::MAX {
        return result;
    }
    let umax = umax + 1;
    if umax & (umax - 1) == 0 {
        return result & (umax - 1);
    }
    let ceiling = u32::MAX - (u32::MAX % umax) - 1;
    while result > ceiling {
        result = next();
    }
    result % umax
}

/// `php_mt_rand_range64()`.
fn range64(next: &mut dyn FnMut() -> u32, umax: u64) -> u64 {
    // PHP 8.2+ (`php_random_range64`): the first 32-bit word is the low half.
    let draw = |next: &mut dyn FnMut() -> u32| {
        let low = u64::from(next());
        (u64::from(next()) << 32) | low
    };
    let mut result = draw(next);
    if umax == u64::MAX {
        return result;
    }
    let umax = umax + 1;
    if umax & (umax - 1) == 0 {
        return result & (umax - 1);
    }
    let ceiling = u64::MAX - (u64::MAX % umax) - 1;
    while result > ceiling {
        result = draw(next);
    }
    result % umax
}

/// `php_mt_rand_range($min, $max)` for `min <= max`.
pub fn rand_range(next: &mut dyn FnMut() -> u32, min: i64, max: i64) -> i64 {
    let umax = max.wrapping_sub(min) as u64;
    let offset = if umax > u64::from(u32::MAX) {
        range64(next, umax)
    } else {
        u64::from(range32(next, umax as u32))
    };
    (offset as i64).wrapping_add(min)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_the_reference_mt19937_sequence() {
        // PHP: mt_srand(1); mt_rand() => 895547922, 2141438069, 1546885062 (31-bit outputs).
        let mut r = MtRand::new(1);
        assert_eq!(
            [r.next_u32() >> 1, r.next_u32() >> 1, r.next_u32() >> 1],
            [895_547_922, 2_141_438_069, 1_546_885_062]
        );
    }

    #[test]
    fn ranges_stay_in_bounds_and_cover_power_of_two_masks() {
        let mut r = MtRand::new(42);
        let mut next = || r.next_u32();
        for _ in 0..200 {
            let v = rand_range(&mut next, -3, 3);
            assert!((-3..=3).contains(&v));
            assert!((0..4).contains(&rand_range(&mut next, 0, 3)));
        }
        assert_eq!(rand_range(&mut next, 5, 5), 5);
        let big = rand_range(&mut next, 0, i64::MAX);
        assert!(big >= 0);
        let full = rand_range(&mut next, i64::MIN, i64::MAX);
        let _ = full;
        let wide = rand_range(&mut next, 0, 1 << 40);
        assert!((0..=1 << 40).contains(&wide));
        let max32 = rand_range(&mut next, 0, i64::from(u32::MAX));
        assert!((0..=i64::from(u32::MAX)).contains(&max32));
    }

    #[test]
    fn reload_continues_the_stream() {
        let mut a = MtRand::new(7);
        let first: Vec<u32> = (0..1300).map(|_| a.next_u32()).collect();
        let mut b = MtRand::new(7);
        let second: Vec<u32> = (0..1300).map(|_| b.next_u32()).collect();
        assert_eq!(first, second);
        assert_ne!(first[0], first[624]);
    }
}
