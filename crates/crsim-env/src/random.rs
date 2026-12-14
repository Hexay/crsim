//! SplittableRandom (SplitMix64), the draws the env module takes for seeds, shuffles and deals.

const GOLDEN_GAMMA: i64 = 0x9e37_79b9_7f4a_7c15_u64 as i64;

#[derive(Clone, Copy, Debug)]
pub struct SplittableRandom {
    seed: i64,
    gamma: i64,
}

fn mix64(z: i64) -> i64 {
    let mut z = z as u64;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    (z ^ (z >> 31)) as i64
}

fn mix32(z: i64) -> i32 {
    let mut z = z as u64;
    z = (z ^ (z >> 33)).wrapping_mul(0x62a9_d9ed_7997_05f5);
    ((z ^ (z >> 28)).wrapping_mul(0xcb24_d0a5_c88c_35b3) >> 32) as i32
}

impl SplittableRandom {
    pub fn new(seed: i64) -> Self {
        SplittableRandom { seed, gamma: GOLDEN_GAMMA }
    }

    fn next_seed(&mut self) -> i64 {
        self.seed = self.seed.wrapping_add(self.gamma);
        self.seed
    }

    pub fn next_int(&mut self) -> i32 {
        mix32(self.next_seed())
    }

    pub fn next_long(&mut self) -> i64 {
        mix64(self.next_seed())
    }

    /// RandomSupport.boundedNextInt(rng, bound).
    pub fn next_int_below(&mut self, bound: i32) -> i32 {
        assert!(bound > 0, "bound must be positive");
        let mut r = self.next_int();
        let m = bound - 1;
        if bound & m == 0 {
            return r & m;
        }
        let mut u = ((r as u32) >> 1) as i32;
        loop {
            r = u % bound;
            if u.wrapping_add(m).wrapping_sub(r) >= 0 {
                return r;
            }
            u = ((self.next_int() as u32) >> 1) as i32;
        }
    }

    /// RandomSupport.boundedNextLong(rng, origin, bound).
    pub fn next_long_between(&mut self, origin: i64, bound: i64) -> i64 {
        assert!(origin < bound, "bound must be greater than origin");
        let mut r = self.next_long();
        let n = bound.wrapping_sub(origin);
        let m = n.wrapping_sub(1);
        if n & m == 0 {
            return (r & m).wrapping_add(origin);
        }
        if n > 0 {
            let mut u = ((r as u64) >> 1) as i64;
            loop {
                r = u % n;
                if u.wrapping_add(m).wrapping_sub(r) >= 0 {
                    return r.wrapping_add(origin);
                }
                u = ((self.next_long() as u64) >> 1) as i64;
            }
        }
        while r < origin || r >= bound {
            r = self.next_long();
        }
        r
    }
}

#[cfg(test)]
mod tests {
    use super::SplittableRandom;

    #[test]
    fn draws_are_the_jdk_s() {
        let mut r = SplittableRandom::new(7);
        let drawn = [
            i64::from(r.next_int()),
            r.next_long(),
            i64::from(r.next_int_below(10)),
            i64::from(r.next_int_below(16)),
            r.next_long_between(-5, 2_147_483_648),
            r.next_long_between(i64::from(i32::MIN), i64::from(i32::MAX) + 1),
            i64::from(r.next_int_below(1_000_003)),
        ];
        assert_eq!(drawn, [-1_629_577_904, 309_689_372_594_955_804, 3, 3, 1_911_482_371, 1_270_786_577, 213_468]);
        assert_eq!(SplittableRandom::new(-3).next_int(), -1_625_965_075);
        assert_eq!(SplittableRandom::new(123_456_789).next_int(), -1_056_833_506);
    }
}
