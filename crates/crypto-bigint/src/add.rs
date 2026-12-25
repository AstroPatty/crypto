use crate::bigint::{BigInt, BigUInt};

impl<const S: usize> BigUInt<S> {
    fn carrying_add(&self, rhs: &BigUInt<S>) -> (BigUInt<S>, bool) {
        let mut carry = false;
        let mut output = [0; S];
        for (i, (&lhs_limb, rhs_limb)) in self.limbs.iter().zip(rhs.limbs).enumerate() {
            (output[i], carry) = lhs_limb.carrying_add(rhs_limb, carry);
        }
        return (BigUInt { limbs: output }, carry);
    }
    fn checked_add(&self, rhs: &BigUInt<S>) -> Option<BigUInt<S>> {
        let (result, carry) = self.carrying_add(rhs);
        if carry { None } else { Some(result) }
    }
    fn wrapping_add(&self, rhs: &BigUInt<S>) -> BigUInt<S> {
        let (result, _) = self.carrying_add(rhs);
        result
    }
}
impl<const S: usize> BigInt<S> {
    fn carrying_add(&self, rhs: &BigInt<S>) -> (BigInt<S>, bool) {
        let lhs: BigUInt<S> = self.clone().into();
        let same_sign = !(self.is_negative() ^ rhs.is_negative());
        let (result_uint, _) = lhs.carrying_add(&rhs.clone().into());
        let result: BigInt<S> = result_uint.into();
        (
            result,
            same_sign && (rhs.is_negative() != result.is_negative()),
        )
    }
    fn checked_add(&self, rhs: &BigInt<S>) -> Option<BigInt<S>> {
        let (result, overflow) = self.carrying_add(rhs);
        if overflow { None } else { Some(result) }
    }
    fn wrapping_add(&self, rhs: &BigInt<S>) -> BigInt<S> {
        self.carrying_add(rhs).0
    }
}

#[cfg(test)]
mod tests {
    use crate::bigint::BigUInt;

    const MAX: u64 = u64::MAX;

    fn big<const S: usize>(limbs: [u64; S]) -> BigUInt<S> {
        BigUInt { limbs }
    }

    fn add<const S: usize>(a: [u64; S], b: [u64; S]) -> ([u64; S], bool) {
        let (sum, carry) = big(a).carrying_add(&big(b));
        (sum.limbs, carry)
    }

    // ---- single limb: checked against native u64 overflowing_add ----

    #[test]
    fn single_limb_matches_u64() {
        let cases = [
            (0u64, 0u64),
            (1, 2),
            (MAX, 0),
            (0, MAX),
            (MAX, 1),
            (1, MAX),
            (MAX, MAX),
            (1 << 63, 1 << 63),
            (MAX - 5, 3),
            (0xdead_beef_cafe_babe, 0x0123_4567_89ab_cdef),
        ];
        for (a, b) in cases {
            let (expected, overflow) = a.overflowing_add(b);
            assert_eq!(add([a], [b]), ([expected], overflow), "{a:#x} + {b:#x}");
        }
    }

    // ---- identities ----

    #[test]
    fn adding_zero_is_identity() {
        let x = [0x1234, MAX, 0, 0xffff_0000_ffff_0000];
        let (sum, carry) = big(x).carrying_add(&BigUInt::zero());
        assert_eq!((sum.limbs, carry), (x, false));
        let (sum, carry) = BigUInt::zero().carrying_add(&big(x));
        assert_eq!((sum.limbs, carry), (x, false));
    }

    #[test]
    fn zero_plus_zero() {
        let (sum, carry) = BigUInt::<4>::zero().carrying_add(&BigUInt::zero());
        assert_eq!((sum.limbs, carry), ([0; 4], false));
    }

    #[test]
    fn one_plus_one() {
        let (sum, carry) = BigUInt::<4>::one().carrying_add(&BigUInt::one());
        assert_eq!((sum.limbs, carry), ([2, 0, 0, 0], false));
    }

    #[test]
    fn addition_is_commutative() {
        let cases = [
            ([MAX, 0, MAX, 5], [1, MAX, 0, MAX]),
            ([MAX; 4], [1, 0, 0, 0]),
            ([0x1234, MAX, 7, 0], [MAX, MAX, MAX, 0]),
            (
                [
                    0x656abd72fb710734,
                    0x73f778aaf6fa5db8,
                    0xbd299753a7677796,
                    0xa66b0d389d95847e,
                ],
                [
                    0x9f8558a628518867,
                    0xd4ea65d003d71684,
                    0x102b938b8743feb6,
                    0x09208a650f3ebdd3,
                ],
            ),
        ];
        for (a, b) in cases {
            assert_eq!(add(a, b), add(b, a), "{a:x?} + {b:x?}");
        }
    }

    // ---- carry between limbs ----

    #[test]
    fn carry_moves_into_next_limb() {
        assert_eq!(add([MAX, 0], [1, 0]), ([0, 1], false));
    }

    #[test]
    fn carry_ripples_through_every_limb() {
        assert_eq!(add([MAX, MAX, MAX, 0], [1, 0, 0, 0]), ([0, 0, 0, 1], false));
    }

    #[test]
    fn carry_ripples_when_max_limb_is_on_the_right() {
        assert_eq!(add([1, 0, 0, 0], [MAX, MAX, MAX, 0]), ([0, 0, 0, 1], false));
    }

    #[test]
    fn carry_into_a_limb_that_becomes_max() {
        // limb 1: (MAX - 1) + 0 + carry = MAX, no further carry
        assert_eq!(add([MAX, MAX - 1, 0], [1, 0, 0]), ([0, MAX, 0], false));
    }

    #[test]
    fn carry_stops_after_one_limb() {
        assert_eq!(add([MAX, 5, 0, 0], [1, 0, 0, 0]), ([0, 6, 0, 0], false));
    }

    #[test]
    fn no_carry_when_limbs_do_not_overflow() {
        assert_eq!(
            add([1, 2, 3, 4], [10, 20, 30, 40]),
            ([11, 22, 33, 44], false)
        );
    }

    #[test]
    fn max_limb_plus_zero_limb_does_not_carry() {
        assert_eq!(add([MAX, 0], [0, 0]), ([MAX, 0], false));
        assert_eq!(add([0, 0], [MAX, 0]), ([MAX, 0], false));
        assert_eq!(add([MAX, MAX], [0, 0]), ([MAX, MAX], false));
    }

    #[test]
    fn max_limbs_with_incoming_carry() {
        // (2^128 - 1) + (2^128 - 1) + low carry: limb 1 is MAX + MAX + 1
        assert_eq!(
            add([MAX, MAX, 0], [MAX, MAX, 0]),
            ([MAX - 1, MAX, 1], false)
        );
    }

    // ---- carry out of the top limb ----

    #[test]
    fn max_plus_one_wraps_to_zero_with_carry() {
        fn check<const S: usize>() {
            let (sum, carry) = big([MAX; S]).carrying_add(&BigUInt::one());
            assert_eq!((sum.limbs, carry), ([0; S], true), "S = {S}");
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
    fn max_plus_max_all_sizes() {
        fn check<const S: usize>() {
            // 2 * (2^(64S) - 1) = 2^(64S + 1) - 2
            let mut expected = [MAX; S];
            expected[0] = MAX - 1;
            assert_eq!(add([MAX; S], [MAX; S]), (expected, true), "S = {S}");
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
    fn top_limb_overflow_only() {
        assert_eq!(add([0, 0, 0, 1 << 63], [0, 0, 0, 1 << 63]), ([0; 4], true));
        assert_eq!(add([0, 0, 0, MAX], [0, 0, 0, 2]), ([0, 0, 0, 1], true));
    }

    #[test]
    fn carry_flag_reflects_top_limb_not_lower_limbs() {
        // lower limb overflows, top limb does not
        assert_eq!(add([MAX, 0], [MAX, 0]), ([MAX - 1, 1], false));
        // lower limb overflows and that carry overflows the top limb
        assert_eq!(add([MAX, MAX], [1, 0]), ([0, 0], true));
    }

    // ---- known-answer vectors (computed with Python arbitrary-precision ints) ----

    #[test]
    fn known_answer_128_bit() {
        assert_eq!(
            add(
                [0xdae445508201e2bd, 0x309d6b79965eda32],
                [0xcdcc69292f45e678, 0x79cb9e86830c71c2],
            ),
            ([0xa8b0ae79b147c935, 0xaa690a00196b4bf5], false)
        );
        assert_eq!(
            add(
                [0x89e7d15f17362f25, 0xe3eff9c0cf44dd3f],
                [0xa26b7f62b1852f27, 0x986e86cb0ab8ab67],
            ),
            ([0x2c5350c1c8bb5e4c, 0x7c5e808bd9fd88a7], true)
        );
    }

    #[test]
    fn known_answer_256_bit() {
        assert_eq!(
            add(
                [
                    0x656abd72fb710734,
                    0x73f778aaf6fa5db8,
                    0xbd299753a7677796,
                    0xa66b0d389d95847e
                ],
                [
                    0x9f8558a628518867,
                    0xd4ea65d003d71684,
                    0x102b938b8743feb6,
                    0x09208a650f3ebdd3
                ],
            ),
            (
                [
                    0x04f0161923c28f9b,
                    0x48e1de7afad1743d,
                    0xcd552adf2eab764d,
                    0xaf8b979dacd44251
                ],
                false
            )
        );
        assert_eq!(
            add(
                [
                    0x0452ef05f542441d,
                    0xaf5570eed8e94b15,
                    0x36a80bdf0023b682,
                    0xed52a24135b00a54
                ],
                [
                    0x0d650372e90794df,
                    0x601e5b4578511608,
                    0xb57a6a1dfaf8cda9,
                    0x6b77730f65bd9acb
                ],
            ),
            (
                [
                    0x11b7f278de49d8fc,
                    0x0f73cc34513a611d,
                    0xec2275fcfb1c842c,
                    0x58ca15509b6da51f
                ],
                true
            )
        );
    }

    // ======== checked_add ========

    fn checked<const S: usize>(a: [u64; S], b: [u64; S]) -> Option<[u64; S]> {
        big(a).checked_add(&big(b)).map(|sum| sum.limbs)
    }

    #[test]
    fn checked_single_limb_matches_u64() {
        let cases = [
            (0u64, 0u64),
            (1, 2),
            (MAX, 0),
            (0, MAX),
            (MAX, 1),
            (1, MAX),
            (MAX, MAX),
            (1 << 63, 1 << 63),
            ((1 << 63) - 1, 1 << 63),
            (0xdead_beef_cafe_babe, 0x0123_4567_89ab_cdef),
        ];
        for (a, b) in cases {
            assert_eq!(
                checked([a], [b]),
                a.checked_add(b).map(|v| [v]),
                "{a:#x} + {b:#x}"
            );
        }
    }

    #[test]
    fn checked_adding_zero_is_identity() {
        let x = [0x1234, MAX, 0, 0xffff_0000_ffff_0000];
        assert_eq!(
            big(x).checked_add(&BigUInt::zero()).map(|s| s.limbs),
            Some(x)
        );
        assert_eq!(
            BigUInt::zero().checked_add(&big(x)).map(|s| s.limbs),
            Some(x)
        );
    }

    #[test]
    fn checked_max_plus_zero_is_some() {
        assert_eq!(
            BigUInt::<4>::zero()
                .checked_add(&big([MAX; 4]))
                .map(|s| s.limbs),
            Some([MAX; 4])
        );
    }

    #[test]
    fn checked_one_plus_one() {
        assert_eq!(
            BigUInt::<4>::one()
                .checked_add(&BigUInt::one())
                .map(|s| s.limbs),
            Some([2, 0, 0, 0])
        );
    }

    #[test]
    fn checked_carry_between_limbs_is_some() {
        assert_eq!(checked([MAX, 0], [1, 0]), Some([0, 1]));
        assert_eq!(
            checked([MAX, MAX, MAX, 0], [1, 0, 0, 0]),
            Some([0, 0, 0, 1])
        );
        assert_eq!(
            checked([MAX, MAX, 0], [MAX, MAX, 0]),
            Some([MAX - 1, MAX, 1])
        );
    }

    #[test]
    fn checked_largest_non_overflowing_sum_is_some() {
        // (2^255 - 1) + 2^255 = 2^256 - 1
        assert_eq!(
            checked([MAX, MAX, MAX, MAX >> 1], [0, 0, 0, 1 << 63]),
            Some([MAX; 4])
        );
        assert_eq!(checked([MAX - 7, MAX], [7, 0]), Some([MAX, MAX]));
    }

    #[test]
    fn checked_max_plus_one_is_none_all_sizes() {
        fn check<const S: usize>() {
            assert!(
                big([MAX; S]).checked_add(&BigUInt::one()).is_none(),
                "S = {S}"
            );
            assert!(
                BigUInt::one().checked_add(&big([MAX; S])).is_none(),
                "S = {S}"
            );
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
    fn checked_max_plus_max_is_none() {
        assert_eq!(checked([MAX; 4], [MAX; 4]), None);
    }

    #[test]
    fn checked_top_limb_overflow_is_none() {
        assert_eq!(checked([0, 0, 0, 1 << 63], [0, 0, 0, 1 << 63]), None);
        assert_eq!(checked([0, 0, 0, MAX], [0, 0, 0, 1]), None);
    }

    #[test]
    fn checked_overflow_via_rippling_carry_is_none() {
        assert_eq!(checked([MAX, MAX], [1, 0]), None);
        assert_eq!(checked([1, 0], [MAX, MAX]), None);
    }

    #[test]
    fn checked_known_answer() {
        assert_eq!(
            checked(
                [
                    0x656abd72fb710734,
                    0x73f778aaf6fa5db8,
                    0xbd299753a7677796,
                    0xa66b0d389d95847e
                ],
                [
                    0x9f8558a628518867,
                    0xd4ea65d003d71684,
                    0x102b938b8743feb6,
                    0x09208a650f3ebdd3
                ],
            ),
            Some([
                0x04f0161923c28f9b,
                0x48e1de7afad1743d,
                0xcd552adf2eab764d,
                0xaf8b979dacd44251
            ])
        );
        assert_eq!(
            checked(
                [
                    0x0452ef05f542441d,
                    0xaf5570eed8e94b15,
                    0x36a80bdf0023b682,
                    0xed52a24135b00a54
                ],
                [
                    0x0d650372e90794df,
                    0x601e5b4578511608,
                    0xb57a6a1dfaf8cda9,
                    0x6b77730f65bd9acb
                ],
            ),
            None
        );
    }

    // ======== wrapping_add ========

    fn wrapping<const S: usize>(a: [u64; S], b: [u64; S]) -> [u64; S] {
        big(a).wrapping_add(&big(b)).limbs
    }

    #[test]
    fn wrapping_single_limb_matches_u64() {
        let cases = [
            (0u64, 0u64),
            (1, 2),
            (MAX, 0),
            (0, MAX),
            (MAX, 1),
            (1, MAX),
            (MAX, MAX),
            (1 << 63, 1 << 63),
            (MAX - 5, 3),
            (0xdead_beef_cafe_babe, 0x0123_4567_89ab_cdef),
        ];
        for (a, b) in cases {
            assert_eq!(wrapping([a], [b]), [a.wrapping_add(b)], "{a:#x} + {b:#x}");
        }
    }

    #[test]
    fn wrapping_zero_plus_zero() {
        assert_eq!(
            BigUInt::<4>::zero().wrapping_add(&BigUInt::zero()).limbs,
            [0; 4]
        );
    }

    #[test]
    fn wrapping_adding_zero_is_identity() {
        let x = [0x1234, MAX, 0, 0xffff_0000_ffff_0000];
        assert_eq!(big(x).wrapping_add(&BigUInt::zero()).limbs, x);
        assert_eq!(BigUInt::zero().wrapping_add(&big(x)).limbs, x);
    }

    #[test]
    fn wrapping_one_plus_one() {
        assert_eq!(
            BigUInt::<4>::one().wrapping_add(&BigUInt::one()).limbs,
            [2, 0, 0, 0]
        );
    }

    #[test]
    fn wrapping_without_overflow_equals_plain_sum() {
        assert_eq!(wrapping([1, 2, 3, 4], [10, 20, 30, 40]), [11, 22, 33, 44]);
        assert_eq!(wrapping([MAX, 0], [1, 0]), [0, 1]);
        assert_eq!(wrapping([MAX, MAX, MAX, 0], [1, 0, 0, 0]), [0, 0, 0, 1]);
        assert_eq!(wrapping([MAX, MAX - 1], [1, 0]), [0, MAX]);
    }

    #[test]
    fn wrapping_is_commutative() {
        let cases = [
            ([MAX, 0, MAX, 5], [1, MAX, 0, MAX]),
            ([MAX; 4], [1, 0, 0, 0]),
            ([0x1234, MAX, 7, 0], [MAX, MAX, MAX, 0]),
        ];
        for (a, b) in cases {
            assert_eq!(wrapping(a, b), wrapping(b, a), "{a:x?} + {b:x?}");
        }
    }

    #[test]
    fn wrapping_max_plus_one_is_zero_all_sizes() {
        fn check<const S: usize>() {
            assert_eq!(
                big([MAX; S]).wrapping_add(&BigUInt::one()).limbs,
                [0; S],
                "S = {S}"
            );
            assert_eq!(
                BigUInt::one().wrapping_add(&big([MAX; S])).limbs,
                [0; S],
                "S = {S}"
            );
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
    fn wrapping_max_plus_max_all_sizes() {
        fn check<const S: usize>() {
            // 2 * (2^(64S) - 1) mod 2^(64S) = 2^(64S) - 2
            let mut expected = [MAX; S];
            expected[0] = MAX - 1;
            assert_eq!(wrapping([MAX; S], [MAX; S]), expected, "S = {S}");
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
    fn wrapping_top_limb_overflow() {
        assert_eq!(wrapping([0, 0, 0, 1 << 63], [0, 0, 0, 1 << 63]), [0; 4]);
        assert_eq!(wrapping([5, 0, 0, MAX], [7, 0, 0, 2]), [12, 0, 0, 1]);
    }

    #[test]
    fn wrapping_matches_carrying_add_sum() {
        let cases = [
            ([MAX; 4], [MAX; 4]),
            ([MAX, MAX, MAX, MAX >> 1], [0, 0, 0, 1 << 63]),
            ([1, 2, 3, 4], [MAX, MAX, MAX, MAX]),
            ([0, 0, 0, 0], [0, 0, 0, 0]),
        ];
        for (a, b) in cases {
            println!("{:?}, {:?}", a, b);
            assert_eq!(wrapping(a, b), add(a, b).0, "{a:x?} + {b:x?}");
        }
    }

    #[test]
    fn wrapping_known_answer() {
        assert_eq!(
            wrapping(
                [0x89e7d15f17362f25, 0xe3eff9c0cf44dd3f],
                [0xa26b7f62b1852f27, 0x986e86cb0ab8ab67],
            ),
            [0x2c5350c1c8bb5e4c, 0x7c5e808bd9fd88a7]
        );
        assert_eq!(
            wrapping(
                [
                    0x0452ef05f542441d,
                    0xaf5570eed8e94b15,
                    0x36a80bdf0023b682,
                    0xed52a24135b00a54
                ],
                [
                    0x0d650372e90794df,
                    0x601e5b4578511608,
                    0xb57a6a1dfaf8cda9,
                    0x6b77730f65bd9acb
                ],
            ),
            [
                0x11b7f278de49d8fc,
                0x0f73cc34513a611d,
                0xec2275fcfb1c842c,
                0x58ca15509b6da51f
            ]
        );
        assert_eq!(
            wrapping(
                [
                    0x656abd72fb710734,
                    0x73f778aaf6fa5db8,
                    0xbd299753a7677796,
                    0xa66b0d389d95847e
                ],
                [
                    0x9f8558a628518867,
                    0xd4ea65d003d71684,
                    0x102b938b8743feb6,
                    0x09208a650f3ebdd3
                ],
            ),
            [
                0x04f0161923c28f9b,
                0x48e1de7afad1743d,
                0xcd552adf2eab764d,
                0xaf8b979dacd44251
            ]
        );
    }

    // ======== BigInt::carrying_add (signed, two's complement) ========
    //
    // Expected behaviour mirrors the native signed `overflowing_add`: the limbs
    // hold the wrapped two's-complement sum and the flag reports signed overflow.

    use crate::bigint::BigInt;

    fn sint<const S: usize>(limbs: [u64; S]) -> BigInt<S> {
        BigInt { limbs }
    }

    /// Sign-extend an i128 into S limbs.
    fn from_i128<const S: usize>(v: i128) -> [u64; S] {
        let fill = if v < 0 { MAX } else { 0 };
        let mut limbs = [fill; S];
        limbs[0] = v as u64;
        if S > 1 {
            limbs[1] = (v >> 64) as u64;
        }
        limbs
    }

    /// Largest positive value: 0x7fff...ffff
    fn smax<const S: usize>() -> [u64; S] {
        let mut l = [MAX; S];
        l[S - 1] = MAX >> 1;
        l
    }

    /// Most negative value: 0x8000...0000
    fn smin<const S: usize>() -> [u64; S] {
        let mut l = [0; S];
        l[S - 1] = 1 << 63;
        l
    }

    fn sadd<const S: usize>(a: [u64; S], b: [u64; S]) -> ([u64; S], bool) {
        let (sum, overflow) = sint(a).carrying_add(&sint(b));
        (sum.limbs, overflow)
    }

    #[test]
    fn signed_single_limb_matches_i64() {
        let cases: [(i64, i64); 14] = [
            (0, 0),
            (1, 2),
            (-1, 1),
            (-1, -1),
            (5, -7),
            (i64::MAX, 0),
            (i64::MAX, 1),
            (i64::MAX, i64::MAX),
            (i64::MIN, 0),
            (i64::MIN, -1),
            (i64::MIN, i64::MIN),
            (i64::MIN, i64::MAX),
            (i64::MIN + 1, -1),
            (0x1234_5678_9abc_def0, -0x0fed_cba9_8765_4321),
        ];
        for (a, b) in cases {
            let (expected, overflow) = a.overflowing_add(b);
            assert_eq!(
                sadd([a as u64], [b as u64]),
                ([expected as u64], overflow),
                "{a} + {b}"
            );
        }
    }

    #[test]
    fn signed_two_limbs_matches_i128() {
        let cases: [(i128, i128); 14] = [
            (0, 0),
            (-1, 1),
            (-1, -1),
            (u64::MAX as i128, 1),
            (-(u64::MAX as i128) - 1, -1),
            (i64::MIN as i128, i64::MIN as i128),
            (i128::MAX, 0),
            (i128::MAX, 1),
            (i128::MAX, i128::MAX),
            (i128::MIN, -1),
            (i128::MIN, i128::MIN),
            (i128::MIN, i128::MAX),
            (
                0x0123_4567_89ab_cdef_fedc_ba98_7654_3210,
                -0x7fff_0000_ffff_0000_1111_2222_3333_4444,
            ),
            (
                -0x5555_aaaa_5555_aaaa_5555_aaaa_5555_aaaa,
                -0x2aaa_5555_2aaa_5555_2aaa_5555_2aaa_5555,
            ),
        ];
        for (a, b) in cases {
            let (expected, overflow) = a.overflowing_add(b);
            assert_eq!(
                sadd(from_i128::<2>(a), from_i128::<2>(b)),
                (from_i128::<2>(expected), overflow),
                "{a} + {b}"
            );
        }
    }

    #[test]
    fn signed_sign_extended_values_add_without_overflow() {
        // Values that fit in i128 never overflow when held in 4 or 8 limbs.
        let cases: [(i128, i128); 8] = [
            (-1, -1),
            (-1, 1),
            (i64::MIN as i128, i64::MIN as i128),
            (i128::MAX, i128::MAX),
            (i128::MIN, i128::MIN),
            (i128::MIN, i128::MAX),
            (i128::MAX, 1),
            (-12345, 678),
        ];
        for (a, b) in cases {
            // compute the exact sum in two's complement over 4 limbs
            let exact = sadd_exact::<4>(a, b);
            assert_eq!(
                sadd(from_i128::<4>(a), from_i128::<4>(b)),
                (exact, false),
                "{a} + {b}"
            );
            let exact = sadd_exact::<8>(a, b);
            assert_eq!(
                sadd(from_i128::<8>(a), from_i128::<8>(b)),
                (exact, false),
                "{a} + {b}"
            );
        }
    }

    /// Exact sum of two i128s, sign-extended into S >= 3 limbs.
    fn sadd_exact<const S: usize>(a: i128, b: i128) -> [u64; S] {
        let (low, overflow) = a.overflowing_add(b);
        let mut limbs = from_i128::<S>(low);
        if overflow {
            // True sum lies outside i128; its sign is the sign of the inputs.
            let fill = if a < 0 { MAX } else { 0 };
            for limb in &mut limbs[2..] {
                *limb = fill;
            }
        }
        limbs
    }

    #[test]
    fn signed_adding_zero_is_identity() {
        let zero: BigInt<4> = BigInt::<4>::zero().into();
        for x in [
            [0x1234, MAX, 0, 7],
            [5, 0, 0, 1 << 63],
            smax::<4>(),
            smin::<4>(),
            [MAX; 4],
        ] {
            let (sum, overflow) = sint(x).carrying_add(&zero);
            assert_eq!((sum.limbs, overflow), (x, false), "{x:x?} + 0");
            let (sum, overflow) = zero.carrying_add(&sint(x));
            assert_eq!((sum.limbs, overflow), (x, false), "0 + {x:x?}");
        }
    }

    #[test]
    fn signed_one_plus_one() {
        let one: BigInt<4> = BigInt::<4>::one().into();
        let (sum, overflow) = one.carrying_add(&one);
        assert_eq!((sum.limbs, overflow), ([2, 0, 0, 0], false));
    }

    #[test]
    fn signed_minus_one_plus_one_is_zero_all_sizes() {
        fn check<const S: usize>() {
            let one: BigInt<S> = BigInt::<S>::one().into();
            let (sum, overflow) = sint([MAX; S]).carrying_add(&one);
            assert_eq!((sum.limbs, overflow), ([0; S], false), "S = {S}");
            let (sum, overflow) = one.carrying_add(&sint([MAX; S]));
            assert_eq!((sum.limbs, overflow), ([0; S], false), "S = {S}");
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
    fn signed_minus_one_plus_minus_one_is_minus_two_all_sizes() {
        fn check<const S: usize>() {
            let mut expected = [MAX; S];
            expected[0] = MAX - 1;
            assert_eq!(sadd([MAX; S], [MAX; S]), (expected, false), "S = {S}");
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
    fn signed_max_plus_one_overflows_to_min_all_sizes() {
        fn check<const S: usize>() {
            let one: BigInt<S> = BigInt::<S>::one().into();
            let (sum, overflow) = sint(smax::<S>()).carrying_add(&one);
            assert_eq!((sum.limbs, overflow), (smin::<S>(), true), "S = {S}");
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
    fn signed_min_plus_minus_one_overflows_to_max_all_sizes() {
        fn check<const S: usize>() {
            assert_eq!(sadd(smin::<S>(), [MAX; S]), (smax::<S>(), true), "S = {S}");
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
    fn signed_max_plus_max_overflows_all_sizes() {
        fn check<const S: usize>() {
            // 2 * MAX wraps to -2
            let mut expected = [MAX; S];
            expected[0] = MAX - 1;
            assert_eq!(sadd(smax::<S>(), smax::<S>()), (expected, true), "S = {S}");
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
    fn signed_min_plus_min_overflows_to_zero_all_sizes() {
        fn check<const S: usize>() {
            assert_eq!(sadd(smin::<S>(), smin::<S>()), ([0; S], true), "S = {S}");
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
    fn signed_mixed_signs_never_overflow() {
        // MAX + MIN = -1
        assert_eq!(sadd(smax::<4>(), smin::<4>()), ([MAX; 4], false));
        assert_eq!(sadd(smin::<4>(), smax::<4>()), ([MAX; 4], false));
        // MAX + (-1) = MAX - 1
        let mut expected = smax::<4>();
        expected[0] = MAX - 1;
        assert_eq!(sadd(smax::<4>(), [MAX; 4]), (expected, false));
        // MIN + 1 = MIN + 1
        let mut expected = smin::<4>();
        expected[0] = 1;
        assert_eq!(sadd(smin::<4>(), [1, 0, 0, 0]), (expected, false));
    }

    #[test]
    fn signed_carry_between_limbs() {
        // 2^64 - 1 (positive) + 1 = 2^64
        assert_eq!(sadd([MAX, 0, 0, 0], [1, 0, 0, 0]), ([0, 1, 0, 0], false));
        // -2^64 + (-1) = -2^64 - 1
        assert_eq!(
            sadd([0, MAX, MAX, MAX], [MAX; 4]),
            ([MAX, MAX - 1, MAX, MAX], false)
        );
    }

    #[test]
    fn signed_addition_is_commutative() {
        let cases = [
            (smax::<4>(), [1, 0, 0, 0]),
            (smin::<4>(), [MAX; 4]),
            ([MAX; 4], [MAX; 4]),
            ([0x1234, MAX, 7, 1 << 63], [MAX, 0, MAX, 0x7000]),
        ];
        for (a, b) in cases {
            assert_eq!(sadd(a, b), sadd(b, a), "{a:x?} + {b:x?}");
        }
    }

    // ======== BigInt::checked_add ========

    fn schecked<const S: usize>(a: [u64; S], b: [u64; S]) -> Option<[u64; S]> {
        sint(a).checked_add(&sint(b)).map(|sum| sum.limbs)
    }

    const I64_CASES: [(i64, i64); 14] = [
        (0, 0),
        (1, 2),
        (-1, 1),
        (-1, -1),
        (5, -7),
        (i64::MAX, 0),
        (i64::MAX, 1),
        (i64::MAX, i64::MAX),
        (i64::MIN, 0),
        (i64::MIN, -1),
        (i64::MIN, i64::MIN),
        (i64::MIN, i64::MAX),
        (i64::MIN + 1, -1),
        (0x1234_5678_9abc_def0, -0x0fed_cba9_8765_4321),
    ];

    const I128_CASES: [(i128, i128); 14] = [
        (0, 0),
        (-1, 1),
        (-1, -1),
        (u64::MAX as i128, 1),
        (-(u64::MAX as i128) - 1, -1),
        (i64::MIN as i128, i64::MIN as i128),
        (i128::MAX, 0),
        (i128::MAX, 1),
        (i128::MAX, i128::MAX),
        (i128::MIN, -1),
        (i128::MIN, i128::MIN),
        (i128::MIN, i128::MAX),
        (
            0x0123_4567_89ab_cdef_fedc_ba98_7654_3210,
            -0x7fff_0000_ffff_0000_1111_2222_3333_4444,
        ),
        (
            -0x5555_aaaa_5555_aaaa_5555_aaaa_5555_aaaa,
            -0x2aaa_5555_2aaa_5555_2aaa_5555_2aaa_5555,
        ),
    ];

    #[test]
    fn signed_checked_single_limb_matches_i64() {
        for (a, b) in I64_CASES {
            assert_eq!(
                schecked([a as u64], [b as u64]),
                a.checked_add(b).map(|v| [v as u64]),
                "{a} + {b}"
            );
        }
    }

    #[test]
    fn signed_checked_two_limbs_matches_i128() {
        for (a, b) in I128_CASES {
            assert_eq!(
                schecked(from_i128::<2>(a), from_i128::<2>(b)),
                a.checked_add(b).map(from_i128::<2>),
                "{a} + {b}"
            );
        }
    }

    #[test]
    fn signed_checked_sign_extended_values_are_some() {
        for (a, b) in I128_CASES {
            assert_eq!(
                schecked(from_i128::<4>(a), from_i128::<4>(b)),
                Some(sadd_exact::<4>(a, b)),
                "{a} + {b}"
            );
        }
    }

    #[test]
    fn signed_checked_adding_zero_is_identity() {
        let zero: BigInt<4> = BigInt::<4>::zero().into();
        for x in [
            [0x1234, MAX, 0, 7],
            [5, 0, 0, 1 << 63],
            smax::<4>(),
            smin::<4>(),
            [MAX; 4],
        ] {
            assert_eq!(
                sint(x).checked_add(&zero).map(|s| s.limbs),
                Some(x),
                "{x:x?} + 0"
            );
            assert_eq!(
                zero.checked_add(&sint(x)).map(|s| s.limbs),
                Some(x),
                "0 + {x:x?}"
            );
        }
    }

    #[test]
    fn signed_checked_one_plus_one() {
        let one: BigInt<4> = BigInt::<4>::one().into();
        assert_eq!(one.checked_add(&one).map(|s| s.limbs), Some([2, 0, 0, 0]));
    }

    #[test]
    fn signed_checked_non_overflowing_edges_all_sizes() {
        fn check<const S: usize>() {
            let one: BigInt<S> = BigInt::<S>::one().into();
            // -1 + 1 = 0
            assert_eq!(
                sint([MAX; S]).checked_add(&one).map(|s| s.limbs),
                Some([0; S]),
                "S = {S}"
            );
            // -1 + -1 = -2
            let mut minus_two = [MAX; S];
            minus_two[0] = MAX - 1;
            assert_eq!(schecked([MAX; S], [MAX; S]), Some(minus_two), "S = {S}");
            // MAX + MIN = -1
            assert_eq!(
                schecked(smax::<S>(), smin::<S>()),
                Some([MAX; S]),
                "S = {S}"
            );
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
    fn signed_checked_overflow_is_none_all_sizes() {
        fn check<const S: usize>() {
            let one: BigInt<S> = BigInt::<S>::one().into();
            assert!(
                sint(smax::<S>()).checked_add(&one).is_none(),
                "MAX + 1, S = {S}"
            );
            assert!(
                one.checked_add(&sint(smax::<S>())).is_none(),
                "1 + MAX, S = {S}"
            );
            assert_eq!(schecked(smin::<S>(), [MAX; S]), None, "MIN + -1, S = {S}");
            assert_eq!(
                schecked(smax::<S>(), smax::<S>()),
                None,
                "MAX + MAX, S = {S}"
            );
            assert_eq!(
                schecked(smin::<S>(), smin::<S>()),
                None,
                "MIN + MIN, S = {S}"
            );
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
    fn signed_checked_is_commutative() {
        let cases = [
            (smax::<4>(), [1, 0, 0, 0]),
            (smin::<4>(), [MAX; 4]),
            ([MAX; 4], [MAX; 4]),
            ([0x1234, MAX, 7, 1 << 63], [MAX, 0, MAX, 0x7000]),
        ];
        for (a, b) in cases {
            assert_eq!(schecked(a, b), schecked(b, a), "{a:x?} + {b:x?}");
        }
    }

    // ======== BigInt::wrapping_add ========

    fn swrapping<const S: usize>(a: [u64; S], b: [u64; S]) -> [u64; S] {
        sint(a).wrapping_add(&sint(b)).limbs
    }

    #[test]
    fn signed_wrapping_single_limb_matches_i64() {
        for (a, b) in I64_CASES {
            assert_eq!(
                swrapping([a as u64], [b as u64]),
                [a.wrapping_add(b) as u64],
                "{a} + {b}"
            );
        }
    }

    #[test]
    fn signed_wrapping_two_limbs_matches_i128() {
        for (a, b) in I128_CASES {
            assert_eq!(
                swrapping(from_i128::<2>(a), from_i128::<2>(b)),
                from_i128::<2>(a.wrapping_add(b)),
                "{a} + {b}"
            );
        }
    }

    #[test]
    fn signed_wrapping_sign_extended_values_are_exact() {
        for (a, b) in I128_CASES {
            assert_eq!(
                swrapping(from_i128::<4>(a), from_i128::<4>(b)),
                sadd_exact::<4>(a, b),
                "{a} + {b}"
            );
            assert_eq!(
                swrapping(from_i128::<8>(a), from_i128::<8>(b)),
                sadd_exact::<8>(a, b),
                "{a} + {b}"
            );
        }
    }

    #[test]
    fn signed_wrapping_adding_zero_is_identity() {
        let zero: BigInt<4> = BigInt::<4>::zero().into();
        for x in [
            [0x1234, MAX, 0, 7],
            [5, 0, 0, 1 << 63],
            smax::<4>(),
            smin::<4>(),
            [MAX; 4],
        ] {
            assert_eq!(sint(x).wrapping_add(&zero).limbs, x, "{x:x?} + 0");
            assert_eq!(zero.wrapping_add(&sint(x)).limbs, x, "0 + {x:x?}");
        }
    }

    #[test]
    fn signed_wrapping_one_plus_one() {
        let one: BigInt<4> = BigInt::<4>::one().into();
        assert_eq!(one.wrapping_add(&one).limbs, [2, 0, 0, 0]);
    }

    #[test]
    fn signed_wrapping_edges_all_sizes() {
        fn check<const S: usize>() {
            let one: BigInt<S> = BigInt::<S>::one().into();
            let mut minus_two = [MAX; S];
            minus_two[0] = MAX - 1;
            // -1 + 1 = 0
            assert_eq!(sint([MAX; S]).wrapping_add(&one).limbs, [0; S], "S = {S}");
            // -1 + -1 = -2
            assert_eq!(swrapping([MAX; S], [MAX; S]), minus_two, "S = {S}");
            // MAX + MIN = -1
            assert_eq!(swrapping(smax::<S>(), smin::<S>()), [MAX; S], "S = {S}");
            // MAX + 1 wraps to MIN
            assert_eq!(
                sint(smax::<S>()).wrapping_add(&one).limbs,
                smin::<S>(),
                "S = {S}"
            );
            // MIN + -1 wraps to MAX
            assert_eq!(swrapping(smin::<S>(), [MAX; S]), smax::<S>(), "S = {S}");
            // MAX + MAX wraps to -2
            assert_eq!(swrapping(smax::<S>(), smax::<S>()), minus_two, "S = {S}");
            // MIN + MIN wraps to 0
            assert_eq!(swrapping(smin::<S>(), smin::<S>()), [0; S], "S = {S}");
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
    fn signed_wrapping_is_commutative() {
        let cases = [
            (smax::<4>(), [1, 0, 0, 0]),
            (smin::<4>(), [MAX; 4]),
            ([MAX; 4], [MAX; 4]),
            ([0x1234, MAX, 7, 1 << 63], [MAX, 0, MAX, 0x7000]),
        ];
        for (a, b) in cases {
            assert_eq!(swrapping(a, b), swrapping(b, a), "{a:x?} + {b:x?}");
        }
    }

    #[test]
    fn signed_wrapping_matches_unsigned_wrapping() {
        // Two's-complement addition produces the same bits as unsigned addition.
        let cases = [
            (smax::<4>(), [1, 0, 0, 0]),
            (smin::<4>(), smin::<4>()),
            ([MAX; 4], [MAX; 4]),
            ([0x1234, MAX, 7, 1 << 63], [MAX, 0, MAX, 0x7000]),
        ];
        for (a, b) in cases {
            assert_eq!(swrapping(a, b), wrapping(a, b), "{a:x?} + {b:x?}");
        }
    }
}
