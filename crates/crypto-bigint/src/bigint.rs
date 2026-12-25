#[derive(Copy, Clone)]
pub(crate) struct BigUInt<const S: usize> {
    pub(crate) limbs: [u64; S], // least -> most significant
}
#[derive(Copy, Clone)]
pub(crate) struct BigInt<const S: usize> {
    pub(crate) limbs: [u64; S], // least -> most significant
}

type UInt128 = BigUInt<2>;
type UInt256 = BigUInt<4>;
type UInt512 = BigUInt<8>;
type UInt1024 = BigUInt<16>;
type UInt2048 = BigUInt<32>;
type UInt4096 = BigUInt<64>;

impl<const S: usize> BigUInt<S> {
    pub(crate) fn zero() -> BigUInt<S> {
        let limbs: [u64; S] = [0; S];
        return BigUInt { limbs };
    }
    pub(crate) fn one() -> BigUInt<S> {
        let mut limbs: [u64; S] = [0; S];
        limbs[0] = 1;
        return BigUInt { limbs };
    }
    pub(crate) fn nbits(&self) -> usize {
        return self.limbs.len() * 64;
    }
    pub(crate) fn nwords(&self) -> usize {
        return self.limbs.len();
    }

    pub(crate) fn get_bit(&self, bitnum: usize) -> Option<bool> {
        let limbnum = bitnum / 64;
        if limbnum > self.nwords() {
            return None;
        }
        let bitnum = bitnum % 64;
        let limb = self.limbs[limbnum];
        let bit = (limb >> bitnum) & 1;
        return Some(bit == 1);
    }
}

impl<const S: usize> BigInt<S> {
    pub(crate) fn zero() -> BigUInt<S> {
        let limbs: [u64; S] = [0; S];
        return BigUInt { limbs };
    }
    pub(crate) fn one() -> BigUInt<S> {
        let mut limbs: [u64; S] = [0; S];
        limbs[0] = 1;
        return BigUInt { limbs };
    }
    pub(crate) fn nbits(&self) -> usize {
        return self.limbs.len() * 64;
    }
    pub(crate) fn nwords(&self) -> usize {
        return self.limbs.len();
    }
    pub(crate) fn is_negative(&self) -> bool {
        (self.limbs[self.nwords() - 1] >> 63) == 1
    }

    pub(crate) fn get_bit(&self, bitnum: usize) -> Option<bool> {
        let limbnum = bitnum / 64;
        if limbnum > self.nwords() {
            return None;
        }
        let bitnum = bitnum % 64;
        let limb = self.limbs[limbnum];
        let bit = (limb >> bitnum) & 1;
        return Some(bit == 1);
    }
}

impl<const S: usize> From<BigUInt<S>> for BigInt<S> {
    fn from(value: BigUInt<S>) -> BigInt<S> {
        BigInt { limbs: value.limbs }
    }
}
impl<const S: usize> From<BigInt<S>> for BigUInt<S> {
    fn from(value: BigInt<S>) -> BigUInt<S> {
        BigUInt { limbs: value.limbs }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAX: u64 = u64::MAX;

    fn big<const S: usize>(limbs: [u64; S]) -> BigUInt<S> {
        BigUInt { limbs }
    }

    fn mul<const S: usize, const O: usize>(a: [u64; S], b: [u64; S]) -> [u64; O] {
        big(a)
            .widening_mul::<O>(&big(b))
            .expect("output of 2*S limbs should always fit the product")
            .limbs
    }

    // ---- single limb: checked against native u128 multiplication ----

    #[test]
    fn single_limb_matches_u128() {
        let cases = [
            (0u64, 0u64),
            (1, 1),
            (2, 3),
            (MAX, 1),
            (MAX, 2),
            (MAX, MAX),
            (1 << 63, 1 << 63),
            (0xdead_beef_cafe_babe, 0x0123_4567_89ab_cdef),
        ];
        for (a, b) in cases {
            let expected = (a as u128) * (b as u128);
            let out: [u64; 2] = mul([a], [b]);
            assert_eq!(
                out,
                [expected as u64, (expected >> 64) as u64],
                "{a:#x} * {b:#x}"
            );
        }
    }

    // ---- identities ----

    #[test]
    fn zero_times_anything_is_zero() {
        let x = big([0x1234, MAX, 0, 0xffff_0000_ffff_0000]);
        let zero = BigUInt::<4>::zero();
        let expected = BigUInt::<8>::zero().limbs;
        assert_eq!(zero.widening_mul::<8>(&x).unwrap().limbs, expected);
        assert_eq!(x.widening_mul::<8>(&zero).unwrap().limbs, expected);
    }

    #[test]
    fn one_is_multiplicative_identity() {
        let x = big([0x1234, MAX, 0, 0xffff_0000_ffff_0000]);
        let one = BigUInt::<4>::one();
        let expected = [0x1234, MAX, 0, 0xffff_0000_ffff_0000, 0, 0, 0, 0];
        assert_eq!(x.widening_mul::<8>(&one).unwrap().limbs, expected);
        assert_eq!(one.widening_mul::<8>(&x).unwrap().limbs, expected);
    }

    #[test]
    fn multiplication_is_commutative() {
        let a = [
            0x1600a35a099950d8,
            0x6b0d549b6f03675a,
            0x3d9c172411e20b8f,
            0x8d116ece1738f7d9,
        ];
        let b = [
            0x0f21ddb66cad4a26,
            0x90c192cfd3ac94af,
            0xf28c105d1fb17c23,
            0xa170b33839263059,
        ];
        assert_eq!(mul::<4, 8>(a, b), mul::<4, 8>(b, a));
    }

    // ---- powers of two / limb shifting ----

    #[test]
    fn multiplying_by_2_pow_64_shifts_one_limb() {
        let a = [0xaaaa, 0xbbbb, 0xcccc, 0xdddd];
        let shift = [0, 1, 0, 0];
        assert_eq!(
            mul::<4, 8>(a, shift),
            [0, 0xaaaa, 0xbbbb, 0xcccc, 0xdddd, 0, 0, 0]
        );
    }

    #[test]
    fn highest_limbs_land_in_top_of_output() {
        // 2^192 * 2^192 = 2^384 -> limb index 6
        let top = [0, 0, 0, 1];
        assert_eq!(mul::<4, 8>(top, top), [0, 0, 0, 0, 0, 0, 1, 0]);
    }

    #[test]
    fn multiplying_by_two_carries_across_limbs() {
        let a = [MAX, MAX, 0, 0];
        let two = [2, 0, 0, 0];
        // (2^128 - 1) * 2 = 2^129 - 2
        assert_eq!(mul::<4, 8>(a, two), [MAX - 1, MAX, 1, 0, 0, 0, 0, 0]);
    }

    // ---- maximal values (carry propagation stress) ----

    #[test]
    fn max_times_max_two_limbs() {
        // (2^128 - 1)^2 = 2^256 - 2^129 + 1
        assert_eq!(mul::<2, 4>([MAX; 2], [MAX; 2]), [1, 0, MAX - 1, MAX]);
    }

    #[test]
    fn max_times_max_four_limbs() {
        // (2^256 - 1)^2 = 2^512 - 2^257 + 1
        assert_eq!(
            mul::<4, 8>([MAX; 4], [MAX; 4]),
            [1, 0, 0, 0, MAX - 1, MAX, MAX, MAX]
        );
    }

    #[test]
    fn max_times_max_all_sizes() {
        fn check<const S: usize, const O: usize>() {
            // (2^(64S) - 1)^2: low limb 1, then S-1 zeros, then MAX-1, then S-1 MAXes
            let mut expected = [0u64; O];
            expected[0] = 1;
            expected[S] = MAX - 1;
            for limb in &mut expected[S + 1..] {
                *limb = MAX;
            }
            assert_eq!(mul::<S, O>([MAX; S], [MAX; S]), expected, "S = {S}");
        }
        check::<1, 2>();
        check::<2, 4>();
        check::<4, 8>();
        check::<8, 16>();
        check::<16, 32>();
        check::<32, 64>();
        check::<64, 128>();
    }

    #[test]
    fn max_times_one_all_sizes() {
        fn check<const S: usize, const O: usize>() {
            let one = BigUInt::<S>::one();
            let mut expected = [0u64; O];
            expected[..S].fill(MAX);
            let out = big([MAX; S]).widening_mul::<O>(&one).unwrap();
            assert_eq!(out.limbs, expected, "S = {S}");
        }
        check::<2, 4>();
        check::<8, 16>();
        check::<64, 128>();
    }

    // ---- known-answer vectors (computed with Python arbitrary-precision ints) ----

    #[test]
    fn known_answer_128_bit() {
        assert_eq!(
            mul::<2, 4>(
                [0xf2a74de452e6b438, 0x6513270e269e0d37],
                [0x0c5c7fd0a6a3a450, 0xd23f0824128b2f33],
            ),
            [
                0xdb4b33b6c3343180,
                0x9dcca67f86cc4f1e,
                0x63b9715a38223aca,
                0x530298f70f6563b7
            ]
        );
        assert_eq!(
            mul::<2, 4>(
                [0x1818e811892f902b, 0x9531985d5d9dc9f8],
                [0xe8e25d940ed90475, 0x36f675cc81e74ef5],
            ),
            [
                0xe8353137ff708fa7,
                0x5b5e8bd34da4cb55,
                0x158fdc07a531d044,
                0x20081872f5541ff6
            ]
        );
    }

    #[test]
    fn known_answer_256_bit() {
        assert_eq!(
            mul::<4, 8>(
                [
                    0x1600a35a099950d8,
                    0x6b0d549b6f03675a,
                    0x3d9c172411e20b8f,
                    0x8d116ece1738f7d9
                ],
                [
                    0x0f21ddb66cad4a26,
                    0x90c192cfd3ac94af,
                    0xf28c105d1fb17c23,
                    0xa170b33839263059
                ],
            ),
            [
                0x14d7626a80187010,
                0xfa0d282761d9bd88,
                0xa3aaeb1811319d01,
                0xc7ecb566d0c16b61,
                0x8371c91618d1724b,
                0xe1e6167e036c8e1e,
                0x23ce316229f9aa9a,
                0x58f61112428d4105,
            ]
        );
        assert_eq!(
            mul::<4, 8>(
                [
                    0x953f48f1a09f76b5,
                    0x0fd630f1f29d0da9,
                    0x95e60af593bd04cf,
                    0x0cb1e29c658cda14
                ],
                [
                    0x3898d190f9ebdacc,
                    0x8e81973e0becd7b0,
                    0x2217beaddbc496cb,
                    0x6b4cb2424a23d596
                ],
            ),
            [
                0x6aa9fafbcf4fba3c,
                0xbc8b9d96e8900768,
                0x0f0e9b92a25a6284,
                0x2f74db17e1de53fa,
                0xbea25763b840d0ef,
                0x50ac5f883a591e5c,
                0x1aea7f5ebb8b4fc5,
                0x0552275d9dfa6250,
            ]
        );
    }

    // ---- type aliases ----

    #[test]
    fn works_through_type_aliases() {
        let a: UInt128 = big([MAX, MAX]);
        let b: UInt128 = big([MAX, MAX]);
        let out: UInt256 = a.widening_mul(&b).unwrap();
        assert_eq!(out.limbs, [1, 0, MAX - 1, MAX]);

        let a: UInt2048 = big([MAX; 32]);
        let one = UInt2048::one();
        let out: UInt4096 = a.widening_mul(&one).unwrap();
        assert_eq!(out.limbs[..32], [MAX; 32]);
        assert_eq!(out.limbs[32..], [0; 32]);
    }

    // ---- output too small ----

    #[test]
    fn output_smaller_than_2s_returns_none() {
        let a = big([MAX; 4]);
        assert!(a.widening_mul::<7>(&a).is_none());
        assert!(a.widening_mul::<4>(&a).is_none());
        assert!(a.widening_mul::<0>(&a).is_none());
    }
}
