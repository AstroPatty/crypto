use crate::bigint::{BigInt, BigUInt};

impl<const S: usize> BigUInt<S> {
    pub(crate) fn widening_mul<const O: usize>(&self, other: &BigUInt<S>) -> Option<BigUInt<O>> {
        let lhs = self.clone().widen::<O>();
        let rhs = other.clone().widen::<O>();
        if lhs.is_none() || rhs.is_none() {
            return None;
        }
        Some(lhs.unwrap().truncating_mul(&rhs.unwrap()))
    }
    pub(crate) fn truncating_mul(&self, other: &BigUInt<S>) -> BigUInt<S> {
        let mut output: [u64; S] = [0; S];

        for i in 0..self.limbs.len() {
            let mut carry: u64 = 0;
            for j in 0..self.limbs.len() {
                if self.limbs[i] == 0 && other.limbs[j] == 0 && carry == 0 {
                    continue;
                } else if (i + j) >= output.len() {
                    continue;
                }
                let prod: u128 = (self.limbs[i] as u128) * (other.limbs[j] as u128)
                    + (output[i + j] as u128)
                    + (carry as u128);
                output[i + j] = prod as u64;
                carry = (prod >> 64) as u64;
            }
            //output[i + self.limbs.len()] = carry;
        }
        BigUInt { limbs: output }
    }
}

impl<const S: usize> BigInt<S> {
    pub(crate) fn widening_mul<const O: usize>(&self, other: &BigInt<S>) -> Option<BigInt<O>> {
        let lhs: BigUInt<O> = self.extend::<O>()?.into();
        let rhs: BigUInt<O> = other.extend::<O>()?.into();
        Some(lhs.truncating_mul(&rhs).into())
    }
}

#[cfg(test)]
mod tests {
    use crate::bigint::{BigInt, BigUInt};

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

    // ---- sizes matching the UInt* type aliases ----

    #[test]
    fn works_at_type_alias_sizes() {
        let a: BigUInt<2> = big([MAX, MAX]);
        let b: BigUInt<2> = big([MAX, MAX]);
        let out: BigUInt<4> = a.widening_mul(&b).unwrap();
        assert_eq!(out.limbs, [1, 0, MAX - 1, MAX]);

        let a: BigUInt<32> = big([MAX; 32]);
        let one = BigUInt::<32>::one();
        let out: BigUInt<64> = a.widening_mul(&one).unwrap();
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

    // ======== BigUInt::widening_mul with extra output room ========

    #[test]
    fn widening_into_more_than_2s_limbs_zero_fills() {
        let out = big([MAX; 2]).widening_mul::<8>(&big([MAX; 2])).unwrap();
        assert_eq!(out.limbs, [1, 0, MAX - 1, MAX, 0, 0, 0, 0]);
        let out = big([MAX; 4]).widening_mul::<16>(&big([MAX; 4])).unwrap();
        let mut expected = [0; 16];
        expected[..8].copy_from_slice(&[1, 0, 0, 0, MAX - 1, MAX, MAX, MAX]);
        assert_eq!(out.limbs, expected);
    }

    // ======== BigUInt::truncating_mul ========

    fn tmul<const S: usize>(a: [u64; S], b: [u64; S]) -> [u64; S] {
        big(a).truncating_mul(&big(b)).limbs
    }

    #[test]
    fn truncating_single_limb_matches_u64_wrapping_mul() {
        let cases = [
            (0u64, 0u64),
            (1, 1),
            (2, 3),
            (MAX, 1),
            (MAX, 2),
            (MAX, MAX),
            (1 << 63, 2),
            (1 << 32, 1 << 32),
            (0xdead_beef_cafe_babe, 0x0123_4567_89ab_cdef),
        ];
        for (a, b) in cases {
            assert_eq!(tmul([a], [b]), [a.wrapping_mul(b)], "{a:#x} * {b:#x}");
        }
    }

    #[test]
    fn truncating_two_limbs_matches_u128_wrapping_mul() {
        let cases: [(u128, u128); 8] = [
            (0, 0),
            (1, u128::MAX),
            (u128::MAX, u128::MAX),
            (u64::MAX as u128, u64::MAX as u128),
            (1 << 64, 1 << 64),
            (1 << 127, 2),
            (
                0x0123_4567_89ab_cdef_fedc_ba98_7654_3210,
                0xf0f0_f0f0_0f0f_0f0f_1234_5678_9abc_def0,
            ),
            (
                0xffff_0000_ffff_0000_ffff_0000_ffff_0000,
                0x0000_ffff_0000_ffff_0000_ffff_0000_ffff,
            ),
        ];
        let split = |v: u128| [v as u64, (v >> 64) as u64];
        for (a, b) in cases {
            assert_eq!(
                tmul(split(a), split(b)),
                split(a.wrapping_mul(b)),
                "{a:#x} * {b:#x}"
            );
        }
    }

    #[test]
    fn truncating_zero_and_one() {
        let x = big([0x1234, MAX, 0, 0xffff_0000_ffff_0000]);
        assert_eq!(x.truncating_mul(&BigUInt::zero()).limbs, [0; 4]);
        assert_eq!(BigUInt::zero().truncating_mul(&x).limbs, [0; 4]);
        assert_eq!(x.truncating_mul(&BigUInt::one()).limbs, x.limbs);
        assert_eq!(BigUInt::one().truncating_mul(&x).limbs, x.limbs);
    }

    #[test]
    fn truncating_product_that_fits_is_exact() {
        assert_eq!(tmul([MAX, 0, 0, 0], [MAX, 0, 0, 0]), [1, MAX - 1, 0, 0]);
        assert_eq!(
            tmul([MAX, MAX, 0, 0], [MAX, MAX, 0, 0]),
            [1, 0, MAX - 1, MAX]
        );
        assert_eq!(tmul([0, 1, 0, 0], [0, 0, 1, 0]), [0, 0, 0, 1]);
    }

    #[test]
    fn truncating_discards_high_limbs() {
        // 2^192 * 2^64 = 2^256 -> 0
        assert_eq!(tmul([0, 0, 0, 1], [0, 1, 0, 0]), [0; 4]);
        // 2^128 * 2^128 = 2^256 -> 0
        assert_eq!(tmul([0, 0, 1, 0], [0, 0, 1, 0]), [0; 4]);
        // (2^192 + 1) * 2^64 = 2^256 + 2^64 -> 2^64
        assert_eq!(tmul([1, 0, 0, 1], [0, 1, 0, 0]), [0, 1, 0, 0]);
    }

    #[test]
    fn truncating_max_times_max_all_sizes() {
        fn check<const S: usize>() {
            // (2^(64S) - 1)^2 mod 2^(64S) = 1
            let mut expected = [0; S];
            expected[0] = 1;
            assert_eq!(tmul([MAX; S], [MAX; S]), expected, "S = {S}");
        }
        check::<1>();
        check::<2>();
        check::<4>();
        check::<8>();
        check::<16>();
        check::<32>();
        check::<64>();
    }

    #[test]
    fn truncating_max_times_two_all_sizes() {
        fn check<const S: usize>() {
            let mut two = [0; S];
            two[0] = 2;
            let mut expected = [MAX; S];
            expected[0] = MAX - 1;
            assert_eq!(tmul([MAX; S], two), expected, "S = {S}");
        }
        check::<1>();
        check::<2>();
        check::<4>();
        check::<8>();
        check::<16>();
        check::<32>();
        check::<64>();
    }

    #[test]
    fn truncating_is_commutative() {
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
        assert_eq!(tmul(a, b), tmul(b, a));
    }

    #[test]
    fn truncating_known_answer_is_low_half_of_full_product() {
        // Same vectors as known_answer_128_bit / known_answer_256_bit, low half only.
        assert_eq!(
            tmul(
                [0xf2a74de452e6b438, 0x6513270e269e0d37],
                [0x0c5c7fd0a6a3a450, 0xd23f0824128b2f33],
            ),
            [0xdb4b33b6c3343180, 0x9dcca67f86cc4f1e]
        );
        assert_eq!(
            tmul(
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
                0xc7ecb566d0c16b61
            ]
        );
    }

    // ======== BigInt::widening_mul (signed, two's complement) ========

    const SMAX: u64 = MAX >> 1; // 0x7fff...
    const SMIN: u64 = 1 << 63; // 0x8000...

    fn sint<const S: usize>(limbs: [u64; S]) -> BigInt<S> {
        BigInt { limbs }
    }

    fn smul<const S: usize, const O: usize>(a: [u64; S], b: [u64; S]) -> [u64; O] {
        sint(a)
            .widening_mul::<O>(&sint(b))
            .expect("output of 2*S limbs should always fit the product")
            .limbs
    }

    /// Sign-extend an i128 into O limbs.
    fn from_i128<const O: usize>(v: i128) -> [u64; O] {
        let mut limbs = [if v < 0 { MAX } else { 0 }; O];
        limbs[0] = v as u64;
        if O > 1 {
            limbs[1] = (v >> 64) as u64;
        }
        limbs
    }

    #[test]
    fn signed_single_limb_matches_i128() {
        let cases: [(i64, i64); 14] = [
            (0, 0),
            (1, 1),
            (-1, 1),
            (-1, -1),
            (3, -7),
            (-3, -7),
            (i64::MAX, i64::MAX),
            (i64::MAX, -1),
            (i64::MIN, 1),
            (i64::MIN, -1),
            (i64::MIN, i64::MIN),
            (i64::MIN, i64::MAX),
            (0, i64::MIN),
            (0x1234_5678_9abc_def0, -0x0fed_cba9_8765_4321),
        ];
        for (a, b) in cases {
            let expected = (a as i128) * (b as i128);
            assert_eq!(
                smul::<1, 2>([a as u64], [b as u64]),
                from_i128::<2>(expected),
                "{a} * {b}"
            );
        }
    }

    #[test]
    fn signed_sign_extended_small_values() {
        // i64 values held in 2 limbs: the product fits in an i128, sign-extended to 4 limbs.
        let cases: [(i64, i64); 6] = [
            (-1, -1),
            (-1, 12345),
            (i64::MIN, i64::MIN),
            (i64::MIN, i64::MAX),
            (i64::MAX, -2),
            (-0x7654_3210, 0x0123_4567),
        ];
        for (a, b) in cases {
            let expected = (a as i128) * (b as i128);
            assert_eq!(
                smul::<2, 4>(from_i128::<2>(a as i128), from_i128::<2>(b as i128)),
                from_i128::<4>(expected),
                "{a} * {b}"
            );
        }
    }

    #[test]
    fn signed_zero_and_one() {
        let x = sint([0x1234, MAX, 0, SMIN | 7]); // negative
        let y = sint([0x1234, MAX, 0, 7]); // positive
        for v in [x, y] {
            let sign = if v.is_negative() { MAX } else { 0 };
            let mut extended = [sign; 8];
            extended[..4].copy_from_slice(&v.limbs);
            assert_eq!(v.widening_mul::<8>(&BigInt::zero()).unwrap().limbs, [0; 8]);
            assert_eq!(BigInt::zero().widening_mul::<8>(&v).unwrap().limbs, [0; 8]);
            assert_eq!(v.widening_mul::<8>(&BigInt::one()).unwrap().limbs, extended);
            assert_eq!(BigInt::one().widening_mul::<8>(&v).unwrap().limbs, extended);
        }
    }

    #[test]
    fn signed_minus_one_squared_is_one_all_sizes() {
        fn check<const S: usize, const O: usize>() {
            let mut one = [0; O];
            one[0] = 1;
            assert_eq!(smul::<S, O>([MAX; S], [MAX; S]), one, "S = {S}");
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
    fn signed_minus_one_times_one_all_sizes() {
        fn check<const S: usize, const O: usize>() {
            let one: BigInt<S> = BigInt::one();
            assert_eq!(
                sint([MAX; S]).widening_mul::<O>(&one).unwrap().limbs,
                [MAX; O],
                "S = {S}"
            );
            assert_eq!(
                one.widening_mul::<O>(&sint([MAX; S])).unwrap().limbs,
                [MAX; O],
                "S = {S}"
            );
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
    fn signed_extremes_all_sizes() {
        fn check<const S: usize, const O: usize>() {
            let mut min = [0; S];
            min[S - 1] = SMIN;
            let mut max = [MAX; S];
            max[S - 1] = SMAX;

            // MIN * MIN = 2^(2B-2): only bit 62 of the top limb set
            let mut expected = [0; O];
            expected[O - 1] = 1 << 62;
            assert_eq!(smul::<S, O>(min, min), expected, "MIN*MIN, S = {S}");

            // MIN * -1 = 2^(B-1): positive, so it does not fit back into S limbs
            let mut expected = [0; O];
            expected[S - 1] = SMIN;
            assert_eq!(smul::<S, O>(min, [MAX; S]), expected, "MIN*-1, S = {S}");

            // MAX * MAX = 2^(2B-2) - 2^B + 1
            let mut expected = [0; O];
            expected[0] = 1;
            expected[S..].fill(MAX);
            expected[O - 1] = MAX >> 2;
            assert_eq!(smul::<S, O>(max, max), expected, "MAX*MAX, S = {S}");

            // MIN * MAX = -2^(2B-2) + 2^(B-1)
            let mut expected = [0; O];
            expected[S - 1] = SMIN;
            expected[O - 1] = 0xc000_0000_0000_0000;
            assert_eq!(smul::<S, O>(min, max), expected, "MIN*MAX, S = {S}");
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
    fn signed_sign_rules() {
        // 3 * -5, -3 * 5, -3 * -5, all in 4 limbs -> 8 limbs
        let three = from_i128::<4>(3);
        let five = from_i128::<4>(5);
        let m3 = from_i128::<4>(-3);
        let m5 = from_i128::<4>(-5);
        assert_eq!(smul::<4, 8>(three, m5), from_i128::<8>(-15));
        assert_eq!(smul::<4, 8>(m3, five), from_i128::<8>(-15));
        assert_eq!(smul::<4, 8>(m3, m5), from_i128::<8>(15));
        assert_eq!(smul::<4, 8>(three, five), from_i128::<8>(15));
    }

    #[test]
    fn signed_is_commutative() {
        let cases = [
            ([0x1234, MAX, 0, SMIN | 7], [MAX, 3, 0, 0x7000]),
            ([MAX; 4], [5, 0, 0, 0]),
            ([0, 0, 0, SMIN], [MAX, MAX, MAX, SMAX]),
        ];
        for (a, b) in cases {
            assert_eq!(smul::<4, 8>(a, b), smul::<4, 8>(b, a), "{a:x?} * {b:x?}");
        }
    }

    #[test]
    fn signed_known_answer_128_bit() {
        // computed with Python arbitrary-precision ints
        assert_eq!(
            smul::<2, 4>(
                [0xc7859faeecc3f80c, 0x251bfd16f2d7d40f], // positive
                [0x2b9c8a231b897d1a, 0xfdd06f12ea9c6c27], // negative
            ),
            [
                0x97f1630cbe710d38,
                0xb4155543107a48d5,
                0x75ec31369d57ed3b,
                0xffaee2e03e83c8db
            ]
        );
        assert_eq!(
            smul::<2, 4>(
                [0xb1793b056870e759, 0xcf76dd9f93854a36], // negative
                [0xa454e113784c26f2, 0xa313edb0dea4776d], // negative
            ),
            [
                0xbad6eb2ee37de822,
                0x6e09d8b9cca0650b,
                0x488f7a08224df0f1,
                0x119e0a3efcef85e8
            ]
        );
    }

    #[test]
    fn signed_known_answer_256_bit() {
        // computed with Python arbitrary-precision ints
        assert_eq!(
            smul::<4, 8>(
                [
                    0x447324943126b9c3,
                    0x039a7b8871cf92e3,
                    0x9ec2d776389605fe,
                    0x73698785747d0a2b
                ],
                [
                    0xe4e3c0d8f9a8df32,
                    0x04cb333aea0ab5a3,
                    0x8073492e4a3ce716,
                    0xfd7e6ac094291129
                ],
            ),
            [
                0xb8512462e8592516,
                0x801d85403298cdff,
                0x2ae5f8503dd6dc6b,
                0x703cb21733935a87,
                0x0c45f6ab0389fcdb,
                0x34f390dca8faf958,
                0x3620cbffc89c73b4,
                0xfedec17aa7604abc,
            ]
        );
        assert_eq!(
            smul::<4, 8>(
                [
                    0x5f514b1a7cc405fd,
                    0x9196bb2c440adfb5,
                    0x3aae892aa418d091,
                    0xe5ae05d7f1441b2f
                ],
                [
                    0xf6f5f1fe37869a8f,
                    0xa1824acf692f3400,
                    0xd3fc5aec5793084b,
                    0xe458a0d26106b425
                ],
            ),
            [
                0x53846cc41a878a53,
                0x7b25d76ebb550a6e,
                0x4ff6ffb93165fb5c,
                0xe67758a39006d939,
                0x39400b1cbf712641,
                0xeb6d2a70326953d7,
                0x169e86ee9dd077ce,
                0x02d7daa586457e24,
            ]
        );
    }

    #[test]
    fn signed_output_smaller_than_2s_returns_none() {
        let a = sint([MAX; 4]);
        assert!(a.widening_mul::<7>(&a).is_none());
        assert!(a.widening_mul::<4>(&a).is_none());
        assert!(a.widening_mul::<0>(&a).is_none());
    }
}
