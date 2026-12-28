use std::ops::Add;

use generic_array::{ArrayLength, GenericArray};

use crate::bigint::{BigInt, BigUInt, Double};

impl<S: ArrayLength + Add> BigUInt<S> {
    pub fn widening_mul(&self, other: &BigUInt<S>) -> BigUInt<Double<S>>
    where
        Double<S>: ArrayLength,
    {
        let lhs = self.clone().widen();
        let rhs = other.clone().widen();
        lhs.truncating_mul(&rhs)
    }
}
impl<S: ArrayLength> BigUInt<S> {
    pub fn truncating_mul(&self, other: &BigUInt<S>) -> BigUInt<S> {
        let mut output: GenericArray<u64, S> = GenericArray::default();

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
        }
        BigUInt { limbs: output }
    }
    pub fn divide(&self, other: u64) -> (BigUInt<S>, u64) {
        let mut output: GenericArray<u64, S> = GenericArray::default();
        let denom = other as u128;
        let mut rem: u128 = 0;
        for (i, &limb) in self.limbs.iter().enumerate().rev() {
            let num = (limb as u128) + (rem << 64);
            (output[i], rem) = ((num / denom) as u64, num % denom);
        }
        let result = BigUInt { limbs: output };
        (result, rem as u64)
    }
}
impl<S: ArrayLength> BigInt<S> {
    pub(crate) fn truncating_mul(&self, other: &BigInt<S>) -> BigInt<S> {
        let lhs: BigUInt<S> = self.clone().into();
        let rhs: BigUInt<S> = other.clone().into();
        lhs.truncating_mul(&rhs).into()
    }
}

impl<S: ArrayLength + Add> BigInt<S> {
    pub(crate) fn widening_mul(&self, other: &BigInt<S>) -> BigInt<Double<S>>
    where
        Double<S>: ArrayLength,
    {
        let lhs: BigUInt<Double<S>> = self.extend().into();
        let rhs: BigUInt<Double<S>> = other.extend().into();
        lhs.truncating_mul(&rhs).into()
    }
}

#[cfg(test)]
mod tests {
    use std::ops::Add;

    use generic_array::sequence::GenericSequence;
    use generic_array::typenum::{U1, U2, U4, U8, U16, U32, U64, Unsigned};
    use generic_array::{ArrayLength, GenericArray, arr};

    use crate::bigint::Double;
    use crate::bigint::{BigInt, BigUInt};

    const MAX: u64 = u64::MAX;

    fn filled<S: ArrayLength>(value: u64) -> GenericArray<u64, S> {
        GenericArray::generate(|_| value)
    }

    fn big<S: ArrayLength>(limbs: GenericArray<u64, S>) -> BigUInt<S> {
        BigUInt { limbs }
    }

    fn mul<S: ArrayLength + Add>(
        a: GenericArray<u64, S>,
        b: GenericArray<u64, S>,
    ) -> GenericArray<u64, Double<S>>
    where
        Double<S>: ArrayLength,
    {
        big(a).widening_mul(&big(b)).limbs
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
            let out: GenericArray<u64, U2> = mul(arr![a], arr![b]);
            assert_eq!(
                out,
                arr![expected as u64, (expected >> 64) as u64],
                "{a:#x} * {b:#x}"
            );
        }
    }

    // ---- identities ----

    #[test]
    fn zero_times_anything_is_zero() {
        let x = big(arr![0x1234, MAX, 0, 0xffff_0000_ffff_0000]);
        let zero = BigUInt::<U4>::zero();
        let expected = BigUInt::<U8>::zero().limbs;
        assert_eq!(zero.widening_mul(&x).limbs, expected);
        assert_eq!(x.widening_mul(&zero).limbs, expected);
    }

    #[test]
    fn one_is_multiplicative_identity() {
        let x = big(arr![0x1234, MAX, 0, 0xffff_0000_ffff_0000]);
        let one = BigUInt::<U4>::one();
        let expected = arr![0x1234, MAX, 0, 0xffff_0000_ffff_0000, 0, 0, 0, 0];
        assert_eq!(x.widening_mul(&one).limbs, expected);
        assert_eq!(one.widening_mul(&x).limbs, expected);
    }

    #[test]
    fn multiplication_is_commutative() {
        let a = arr![
            0x1600a35a099950d8,
            0x6b0d549b6f03675a,
            0x3d9c172411e20b8f,
            0x8d116ece1738f7d9,
        ];
        let b = arr![
            0x0f21ddb66cad4a26,
            0x90c192cfd3ac94af,
            0xf28c105d1fb17c23,
            0xa170b33839263059,
        ];
        assert_eq!(mul::<U4>(a, b), mul::<U4>(b, a));
    }

    // ---- powers of two / limb shifting ----

    #[test]
    fn multiplying_by_2_pow_64_shifts_one_limb() {
        let a = arr![0xaaaa, 0xbbbb, 0xcccc, 0xdddd];
        let shift = arr![0, 1, 0, 0];
        assert_eq!(
            mul::<U4>(a, shift),
            arr![0, 0xaaaa, 0xbbbb, 0xcccc, 0xdddd, 0, 0, 0]
        );
    }

    #[test]
    fn highest_limbs_land_in_top_of_output() {
        // 2^192 * 2^192 = 2^384 -> limb index 6
        let top = arr![0, 0, 0, 1];
        assert_eq!(mul::<U4>(top, top), arr![0, 0, 0, 0, 0, 0, 1, 0]);
    }

    #[test]
    fn multiplying_by_two_carries_across_limbs() {
        let a = arr![MAX, MAX, 0, 0];
        let two = arr![2, 0, 0, 0];
        // (2^128 - 1) * 2 = 2^129 - 2
        assert_eq!(mul::<U4>(a, two), arr![MAX - 1, MAX, 1, 0, 0, 0, 0, 0]);
    }

    // ---- maximal values (carry propagation stress) ----

    #[test]
    fn max_times_max_two_limbs() {
        // (2^128 - 1)^2 = 2^256 - 2^129 + 1
        assert_eq!(
            mul::<U2>(arr![MAX; U2], arr![MAX; U2]),
            arr![1, 0, MAX - 1, MAX]
        );
    }

    #[test]
    fn max_times_max_four_limbs() {
        // (2^256 - 1)^2 = 2^512 - 2^257 + 1
        assert_eq!(
            mul::<U4>(arr![MAX; U4], arr![MAX; U4]),
            arr![1, 0, 0, 0, MAX - 1, MAX, MAX, MAX]
        );
    }

    #[test]
    fn max_times_max_all_sizes() {
        fn check<S: ArrayLength + Add>()
        where
            Double<S>: ArrayLength,
        {
            // (2^(64S) - 1)^2: low limb 1, then S-1 zeros, then MAX-1, then S-1 MAXes
            let mut expected = filled::<Double<S>>(0);
            expected[0] = 1;
            expected[S::USIZE] = MAX - 1;
            for limb in &mut expected[S::USIZE + 1..] {
                *limb = MAX;
            }
            assert_eq!(
                mul::<S>(filled::<S>(MAX), filled::<S>(MAX)),
                expected,
                "S = {}",
                S::USIZE
            );
        }
        check::<U1>();
        check::<U2>();
        check::<U4>();
        check::<U8>();
        check::<U16>();
        check::<U32>();
        check::<U64>();
    }

    #[test]
    fn max_times_one_all_sizes() {
        fn check<S: ArrayLength + Add>()
        where
            Double<S>: ArrayLength,
        {
            let one = BigUInt::<S>::one();
            let mut expected = filled::<Double<S>>(0);
            expected[..S::USIZE].fill(MAX);
            let out = big(filled::<S>(MAX)).widening_mul(&one);
            assert_eq!(out.limbs, expected, "S = {}", S::USIZE);
        }
        check::<U2>();
        check::<U8>();
        check::<U64>();
    }

    // ---- known-answer vectors (computed with Python arbitrary-precision ints) ----

    #[test]
    fn known_answer_128_bit() {
        assert_eq!(
            mul::<U2>(
                arr![0xf2a74de452e6b438, 0x6513270e269e0d37],
                arr![0x0c5c7fd0a6a3a450, 0xd23f0824128b2f33],
            ),
            arr![
                0xdb4b33b6c3343180,
                0x9dcca67f86cc4f1e,
                0x63b9715a38223aca,
                0x530298f70f6563b7
            ]
        );
        assert_eq!(
            mul::<U2>(
                arr![0x1818e811892f902b, 0x9531985d5d9dc9f8],
                arr![0xe8e25d940ed90475, 0x36f675cc81e74ef5],
            ),
            arr![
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
            mul::<U4>(
                arr![
                    0x1600a35a099950d8,
                    0x6b0d549b6f03675a,
                    0x3d9c172411e20b8f,
                    0x8d116ece1738f7d9
                ],
                arr![
                    0x0f21ddb66cad4a26,
                    0x90c192cfd3ac94af,
                    0xf28c105d1fb17c23,
                    0xa170b33839263059
                ],
            ),
            arr![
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
            mul::<U4>(
                arr![
                    0x953f48f1a09f76b5,
                    0x0fd630f1f29d0da9,
                    0x95e60af593bd04cf,
                    0x0cb1e29c658cda14
                ],
                arr![
                    0x3898d190f9ebdacc,
                    0x8e81973e0becd7b0,
                    0x2217beaddbc496cb,
                    0x6b4cb2424a23d596
                ],
            ),
            arr![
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

    // ---- common sizes ----

    #[test]
    fn works_at_common_sizes() {
        let a: BigUInt<U2> = big(arr![MAX, MAX]);
        let b: BigUInt<U2> = big(arr![MAX, MAX]);
        let out: BigUInt<U4> = a.widening_mul(&b);
        assert_eq!(out.limbs, arr![1, 0, MAX - 1, MAX]);

        let a: BigUInt<U32> = big(arr![MAX; U32]);
        let one = BigUInt::<U32>::one();
        let out: BigUInt<U64> = a.widening_mul(&one);
        assert_eq!(out.limbs[..32], [MAX; 32]);
        assert_eq!(out.limbs[32..], [0; 32]);
    }

    // ======== BigUInt::truncating_mul ========

    fn tmul<S: ArrayLength>(
        a: GenericArray<u64, S>,
        b: GenericArray<u64, S>,
    ) -> GenericArray<u64, S> {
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
            assert_eq!(
                tmul(arr![a], arr![b]),
                arr![a.wrapping_mul(b)],
                "{a:#x} * {b:#x}"
            );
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
        let split = |v: u128| arr![v as u64, (v >> 64) as u64];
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
        let x = big(arr![0x1234, MAX, 0, 0xffff_0000_ffff_0000]);
        assert_eq!(x.truncating_mul(&BigUInt::zero()).limbs, arr![0; U4]);
        assert_eq!(BigUInt::zero().truncating_mul(&x).limbs, arr![0; U4]);
        assert_eq!(x.truncating_mul(&BigUInt::one()).limbs, x.limbs);
        assert_eq!(BigUInt::one().truncating_mul(&x).limbs, x.limbs);
    }

    #[test]
    fn truncating_product_that_fits_is_exact() {
        assert_eq!(
            tmul(arr![MAX, 0, 0, 0], arr![MAX, 0, 0, 0]),
            arr![1, MAX - 1, 0, 0]
        );
        assert_eq!(
            tmul(arr![MAX, MAX, 0, 0], arr![MAX, MAX, 0, 0]),
            arr![1, 0, MAX - 1, MAX]
        );
        assert_eq!(tmul(arr![0, 1, 0, 0], arr![0, 0, 1, 0]), arr![0, 0, 0, 1]);
    }

    #[test]
    fn truncating_discards_high_limbs() {
        // 2^192 * 2^64 = 2^256 -> 0
        assert_eq!(tmul(arr![0, 0, 0, 1], arr![0, 1, 0, 0]), arr![0; U4]);
        // 2^128 * 2^128 = 2^256 -> 0
        assert_eq!(tmul(arr![0, 0, 1, 0], arr![0, 0, 1, 0]), arr![0; U4]);
        // (2^192 + 1) * 2^64 = 2^256 + 2^64 -> 2^64
        assert_eq!(tmul(arr![1, 0, 0, 1], arr![0, 1, 0, 0]), arr![0, 1, 0, 0]);
    }

    #[test]
    fn truncating_max_times_max_all_sizes() {
        fn check<S: ArrayLength>() {
            // (2^(64S) - 1)^2 mod 2^(64S) = 1
            let mut expected = filled::<S>(0);
            expected[0] = 1;
            assert_eq!(
                tmul(filled::<S>(MAX), filled::<S>(MAX)),
                expected,
                "S = {}",
                S::USIZE
            );
        }
        check::<U1>();
        check::<U2>();
        check::<U4>();
        check::<U8>();
        check::<U16>();
        check::<U32>();
        check::<U64>();
    }

    #[test]
    fn truncating_max_times_two_all_sizes() {
        fn check<S: ArrayLength>() {
            let mut two = filled::<S>(0);
            two[0] = 2;
            let mut expected = filled::<S>(MAX);
            expected[0] = MAX - 1;
            assert_eq!(tmul(filled::<S>(MAX), two), expected, "S = {}", S::USIZE);
        }
        check::<U1>();
        check::<U2>();
        check::<U4>();
        check::<U8>();
        check::<U16>();
        check::<U32>();
        check::<U64>();
    }

    #[test]
    fn truncating_is_commutative() {
        let a = arr![
            0x1600a35a099950d8,
            0x6b0d549b6f03675a,
            0x3d9c172411e20b8f,
            0x8d116ece1738f7d9,
        ];
        let b = arr![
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
                arr![0xf2a74de452e6b438, 0x6513270e269e0d37],
                arr![0x0c5c7fd0a6a3a450, 0xd23f0824128b2f33],
            ),
            arr![0xdb4b33b6c3343180, 0x9dcca67f86cc4f1e]
        );
        assert_eq!(
            tmul(
                arr![
                    0x1600a35a099950d8,
                    0x6b0d549b6f03675a,
                    0x3d9c172411e20b8f,
                    0x8d116ece1738f7d9
                ],
                arr![
                    0x0f21ddb66cad4a26,
                    0x90c192cfd3ac94af,
                    0xf28c105d1fb17c23,
                    0xa170b33839263059
                ],
            ),
            arr![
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

    fn sint<S: ArrayLength>(limbs: GenericArray<u64, S>) -> BigInt<S> {
        BigInt { limbs }
    }

    fn swiden<S: ArrayLength + Add>(a: &BigInt<S>, b: &BigInt<S>) -> BigInt<Double<S>>
    where
        Double<S>: ArrayLength,
    {
        a.widening_mul(b)
    }

    fn smul<S: ArrayLength + Add>(
        a: GenericArray<u64, S>,
        b: GenericArray<u64, S>,
    ) -> GenericArray<u64, Double<S>>
    where
        Double<S>: ArrayLength,
    {
        swiden(&sint(a), &sint(b)).limbs
    }

    /// Sign-extend an i128 into O limbs.
    fn from_i128<O: ArrayLength>(v: i128) -> GenericArray<u64, O> {
        let mut limbs = filled::<O>(if v < 0 { MAX } else { 0 });
        limbs[0] = v as u64;
        if O::USIZE > 1 {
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
                smul::<U1>(arr![a as u64], arr![b as u64]),
                from_i128::<U2>(expected),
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
                smul::<U2>(from_i128::<U2>(a as i128), from_i128::<U2>(b as i128)),
                from_i128::<U4>(expected),
                "{a} * {b}"
            );
        }
    }

    #[test]
    fn signed_zero_and_one() {
        let x = sint(arr![0x1234, MAX, 0, SMIN | 7]); // negative
        let y = sint(arr![0x1234, MAX, 0, 7]); // positive
        for v in [x, y] {
            let sign = if v.is_negative() { MAX } else { 0 };
            let mut extended = arr![sign; U8];
            extended[..4].copy_from_slice(&v.limbs);
            assert_eq!(swiden(&v, &BigInt::zero()).limbs, arr![0; U8]);
            assert_eq!(swiden(&BigInt::zero(), &v).limbs, arr![0; U8]);
            assert_eq!(swiden(&v, &BigInt::one()).limbs, extended);
            assert_eq!(swiden(&BigInt::one(), &v).limbs, extended);
        }
    }

    #[test]
    fn signed_minus_one_squared_is_one_all_sizes() {
        fn check<S: ArrayLength + Add>()
        where
            Double<S>: ArrayLength,
        {
            let mut one = filled::<Double<S>>(0);
            one[0] = 1;
            assert_eq!(
                smul::<S>(filled::<S>(MAX), filled::<S>(MAX)),
                one,
                "S = {}",
                S::USIZE
            );
        }
        check::<U1>();
        check::<U2>();
        check::<U4>();
        check::<U8>();
        check::<U16>();
        check::<U32>();
        check::<U64>();
    }

    #[test]
    fn signed_minus_one_times_one_all_sizes() {
        fn check<S: ArrayLength + Add>()
        where
            Double<S>: ArrayLength,
        {
            let one: BigInt<S> = BigInt::one();
            assert_eq!(
                swiden(&sint(filled::<S>(MAX)), &one).limbs,
                filled::<Double<S>>(MAX),
                "S = {}",
                S::USIZE
            );
            assert_eq!(
                swiden(&one, &sint(filled::<S>(MAX))).limbs,
                filled::<Double<S>>(MAX),
                "S = {}",
                S::USIZE
            );
        }
        check::<U1>();
        check::<U2>();
        check::<U4>();
        check::<U8>();
        check::<U16>();
        check::<U32>();
        check::<U64>();
    }

    #[test]
    fn signed_extremes_all_sizes() {
        fn check<S: ArrayLength + Add>()
        where
            Double<S>: ArrayLength,
        {
            let mut min = filled::<S>(0);
            min[S::USIZE - 1] = SMIN;
            let mut max = filled::<S>(MAX);
            max[S::USIZE - 1] = SMAX;

            // MIN * MIN = 2^(2B-2): only bit 62 of the top limb set
            let mut expected = filled::<Double<S>>(0);
            expected[Double::<S>::USIZE - 1] = 1 << 62;
            assert_eq!(
                smul::<S>(min.clone(), min.clone()),
                expected,
                "MIN*MIN, S = {}",
                S::USIZE
            );

            // MIN * -1 = 2^(B-1): positive, so it does not fit back into S limbs
            let mut expected = filled::<Double<S>>(0);
            expected[S::USIZE - 1] = SMIN;
            assert_eq!(
                smul::<S>(min.clone(), filled::<S>(MAX)),
                expected,
                "MIN*-1, S = {}",
                S::USIZE
            );

            // MAX * MAX = 2^(2B-2) - 2^B + 1
            let mut expected = filled::<Double<S>>(0);
            expected[0] = 1;
            expected[S::USIZE..].fill(MAX);
            expected[Double::<S>::USIZE - 1] = MAX >> 2;
            assert_eq!(
                smul::<S>(max.clone(), max.clone()),
                expected,
                "MAX*MAX, S = {}",
                S::USIZE
            );

            // MIN * MAX = -2^(2B-2) + 2^(B-1)
            let mut expected = filled::<Double<S>>(0);
            expected[S::USIZE - 1] = SMIN;
            expected[Double::<S>::USIZE - 1] = 0xc000_0000_0000_0000;
            assert_eq!(smul::<S>(min, max), expected, "MIN*MAX, S = {}", S::USIZE);
        }
        check::<U1>();
        check::<U2>();
        check::<U4>();
        check::<U8>();
        check::<U16>();
        check::<U32>();
        check::<U64>();
    }

    #[test]
    fn signed_sign_rules() {
        // 3 * -5, -3 * 5, -3 * -5, all in 4 limbs -> 8 limbs
        let three = from_i128::<U4>(3);
        let five = from_i128::<U4>(5);
        let m3 = from_i128::<U4>(-3);
        let m5 = from_i128::<U4>(-5);
        assert_eq!(smul::<U4>(three, m5), from_i128::<U8>(-15));
        assert_eq!(smul::<U4>(m3, five), from_i128::<U8>(-15));
        assert_eq!(smul::<U4>(m3, m5), from_i128::<U8>(15));
        assert_eq!(smul::<U4>(three, five), from_i128::<U8>(15));
    }

    #[test]
    fn signed_is_commutative() {
        let cases = [
            (arr![0x1234, MAX, 0, SMIN | 7], arr![MAX, 3, 0, 0x7000]),
            (arr![MAX; U4], arr![5, 0, 0, 0]),
            (arr![0, 0, 0, SMIN], arr![MAX, MAX, MAX, SMAX]),
        ];
        for (a, b) in cases {
            assert_eq!(smul::<U4>(a, b), smul::<U4>(b, a), "{a:x?} * {b:x?}");
        }
    }

    #[test]
    fn signed_known_answer_128_bit() {
        // computed with Python arbitrary-precision ints
        assert_eq!(
            smul::<U2>(
                arr![0xc7859faeecc3f80c, 0x251bfd16f2d7d40f], // positive
                arr![0x2b9c8a231b897d1a, 0xfdd06f12ea9c6c27], // negative
            ),
            arr![
                0x97f1630cbe710d38,
                0xb4155543107a48d5,
                0x75ec31369d57ed3b,
                0xffaee2e03e83c8db
            ]
        );
        assert_eq!(
            smul::<U2>(
                arr![0xb1793b056870e759, 0xcf76dd9f93854a36], // negative
                arr![0xa454e113784c26f2, 0xa313edb0dea4776d], // negative
            ),
            arr![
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
            smul::<U4>(
                arr![
                    0x447324943126b9c3,
                    0x039a7b8871cf92e3,
                    0x9ec2d776389605fe,
                    0x73698785747d0a2b
                ],
                arr![
                    0xe4e3c0d8f9a8df32,
                    0x04cb333aea0ab5a3,
                    0x8073492e4a3ce716,
                    0xfd7e6ac094291129
                ],
            ),
            arr![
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
            smul::<U4>(
                arr![
                    0x5f514b1a7cc405fd,
                    0x9196bb2c440adfb5,
                    0x3aae892aa418d091,
                    0xe5ae05d7f1441b2f
                ],
                arr![
                    0xf6f5f1fe37869a8f,
                    0xa1824acf692f3400,
                    0xd3fc5aec5793084b,
                    0xe458a0d26106b425
                ],
            ),
            arr![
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
}
