use generic_array::{ArrayLength, GenericArray};

use crate::bigint::{BigInt, BigUInt};

impl<S: ArrayLength> BigUInt<S> {
    pub(crate) fn carrying_add(&self, rhs: &BigUInt<S>) -> (BigUInt<S>, bool) {
        let mut carry = false;
        let mut output = GenericArray::<u64, S>::default();
        for (i, (&lhs_limb, &rhs_limb)) in self.limbs.iter().zip(&rhs.limbs).enumerate() {
            (output[i], carry) = lhs_limb.carrying_add(rhs_limb, carry);
        }
        return (BigUInt { limbs: output }, carry);
    }
    pub(crate) fn checked_add(&self, rhs: &BigUInt<S>) -> Option<BigUInt<S>> {
        let (result, carry) = self.carrying_add(rhs);
        if carry { None } else { Some(result) }
    }
    pub(crate) fn wrapping_add(&self, rhs: &BigUInt<S>) -> BigUInt<S> {
        let (result, _) = self.carrying_add(rhs);
        result
    }

    pub(crate) fn wrapping_subtract(&self, rhs: &BigUInt<S>) -> BigUInt<S> {
        let mut limbs: GenericArray<u64, S> = GenericArray::default();
        let mut borrow = false;
        for (i, lhs) in self.limbs.iter().enumerate() {
            (limbs[i], borrow) = lhs.borrowing_sub(rhs.limbs[i], borrow);
        }
        BigUInt { limbs }
    }
}
impl<S: ArrayLength> BigInt<S> {
    pub(crate) fn carrying_add(&self, rhs: &BigInt<S>) -> (BigInt<S>, bool) {
        let lhs: BigUInt<S> = self.clone().into();
        let same_sign = !(self.is_negative() ^ rhs.is_negative());
        let (result_uint, _) = lhs.carrying_add(&rhs.clone().into());
        let result: BigInt<S> = result_uint.into();
        let carry = same_sign && (rhs.is_negative() != result.is_negative());
        (result, carry)
    }
    pub(crate) fn checked_add(&self, rhs: &BigInt<S>) -> Option<BigInt<S>> {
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
    use generic_array::sequence::GenericSequence;
    use generic_array::typenum::{U1, U2, U4, U8, U16, U32, U64};
    use generic_array::{ArrayLength, GenericArray, arr};

    const MAX: u64 = u64::MAX;

    fn filled<S: ArrayLength>(value: u64) -> GenericArray<u64, S> {
        GenericArray::generate(|_| value)
    }

    fn big<S: ArrayLength>(limbs: GenericArray<u64, S>) -> BigUInt<S> {
        BigUInt { limbs }
    }

    fn add<S: ArrayLength>(
        a: GenericArray<u64, S>,
        b: GenericArray<u64, S>,
    ) -> (GenericArray<u64, S>, bool) {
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
            assert_eq!(
                add(arr![a], arr![b]),
                (arr![expected], overflow),
                "{a:#x} + {b:#x}"
            );
        }
    }

    // ---- identities ----

    #[test]
    fn adding_zero_is_identity() {
        let x = arr![0x1234, MAX, 0, 0xffff_0000_ffff_0000];
        let (sum, carry) = big(x).carrying_add(&BigUInt::zero());
        assert_eq!((sum.limbs, carry), (x, false));
        let (sum, carry) = BigUInt::zero().carrying_add(&big(x));
        assert_eq!((sum.limbs, carry), (x, false));
    }

    #[test]
    fn zero_plus_zero() {
        let (sum, carry) = BigUInt::<U4>::zero().carrying_add(&BigUInt::zero());
        assert_eq!((sum.limbs, carry), (arr![0; U4], false));
    }

    #[test]
    fn one_plus_one() {
        let (sum, carry) = BigUInt::<U4>::one().carrying_add(&BigUInt::one());
        assert_eq!((sum.limbs, carry), (arr![2, 0, 0, 0], false));
    }

    #[test]
    fn addition_is_commutative() {
        let cases = [
            (arr![MAX, 0, MAX, 5], arr![1, MAX, 0, MAX]),
            (arr![MAX; U4], arr![1, 0, 0, 0]),
            (arr![0x1234, MAX, 7, 0], arr![MAX, MAX, MAX, 0]),
            (
                arr![
                    0x656abd72fb710734,
                    0x73f778aaf6fa5db8,
                    0xbd299753a7677796,
                    0xa66b0d389d95847e,
                ],
                arr![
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
        assert_eq!(add(arr![MAX, 0], arr![1, 0]), (arr![0, 1], false));
    }

    #[test]
    fn carry_ripples_through_every_limb() {
        assert_eq!(
            add(arr![MAX, MAX, MAX, 0], arr![1, 0, 0, 0]),
            (arr![0, 0, 0, 1], false)
        );
    }

    #[test]
    fn carry_ripples_when_max_limb_is_on_the_right() {
        assert_eq!(
            add(arr![1, 0, 0, 0], arr![MAX, MAX, MAX, 0]),
            (arr![0, 0, 0, 1], false)
        );
    }

    #[test]
    fn carry_into_a_limb_that_becomes_max() {
        // limb 1: (MAX - 1) + 0 + carry = MAX, no further carry
        assert_eq!(
            add(arr![MAX, MAX - 1, 0], arr![1, 0, 0]),
            (arr![0, MAX, 0], false)
        );
    }

    #[test]
    fn carry_stops_after_one_limb() {
        assert_eq!(
            add(arr![MAX, 5, 0, 0], arr![1, 0, 0, 0]),
            (arr![0, 6, 0, 0], false)
        );
    }

    #[test]
    fn no_carry_when_limbs_do_not_overflow() {
        assert_eq!(
            add(arr![1, 2, 3, 4], arr![10, 20, 30, 40]),
            (arr![11, 22, 33, 44], false)
        );
    }

    #[test]
    fn max_limb_plus_zero_limb_does_not_carry() {
        assert_eq!(add(arr![MAX, 0], arr![0, 0]), (arr![MAX, 0], false));
        assert_eq!(add(arr![0, 0], arr![MAX, 0]), (arr![MAX, 0], false));
        assert_eq!(add(arr![MAX, MAX], arr![0, 0]), (arr![MAX, MAX], false));
    }

    #[test]
    fn max_limbs_with_incoming_carry() {
        // (2^128 - 1) + (2^128 - 1) + low carry: limb 1 is MAX + MAX + 1
        assert_eq!(
            add(arr![MAX, MAX, 0], arr![MAX, MAX, 0]),
            (arr![MAX - 1, MAX, 1], false)
        );
    }

    // ---- carry out of the top limb ----

    #[test]
    fn max_plus_one_wraps_to_zero_with_carry() {
        fn check<S: ArrayLength>() {
            let (sum, carry) = big(filled::<S>(MAX)).carrying_add(&BigUInt::one());
            assert_eq!(
                (sum.limbs, carry),
                (filled::<S>(0), true),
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
    fn max_plus_max_all_sizes() {
        fn check<S: ArrayLength>() {
            // 2 * (2^(64S) - 1) = 2^(64S + 1) - 2
            let mut expected = filled::<S>(MAX);
            expected[0] = MAX - 1;
            assert_eq!(
                add(filled::<S>(MAX), filled::<S>(MAX)),
                (expected, true),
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
    fn top_limb_overflow_only() {
        assert_eq!(
            add(arr![0, 0, 0, 1 << 63], arr![0, 0, 0, 1 << 63]),
            (arr![0; U4], true)
        );
        assert_eq!(
            add(arr![0, 0, 0, MAX], arr![0, 0, 0, 2]),
            (arr![0, 0, 0, 1], true)
        );
    }

    #[test]
    fn carry_flag_reflects_top_limb_not_lower_limbs() {
        // lower limb overflows, top limb does not
        assert_eq!(add(arr![MAX, 0], arr![MAX, 0]), (arr![MAX - 1, 1], false));
        // lower limb overflows and that carry overflows the top limb
        assert_eq!(add(arr![MAX, MAX], arr![1, 0]), (arr![0, 0], true));
    }

    // ---- known-answer vectors (computed with Python arbitrary-precision ints) ----

    #[test]
    fn known_answer_128_bit() {
        assert_eq!(
            add(
                arr![0xdae445508201e2bd, 0x309d6b79965eda32],
                arr![0xcdcc69292f45e678, 0x79cb9e86830c71c2],
            ),
            (arr![0xa8b0ae79b147c935, 0xaa690a00196b4bf5], false)
        );
        assert_eq!(
            add(
                arr![0x89e7d15f17362f25, 0xe3eff9c0cf44dd3f],
                arr![0xa26b7f62b1852f27, 0x986e86cb0ab8ab67],
            ),
            (arr![0x2c5350c1c8bb5e4c, 0x7c5e808bd9fd88a7], true)
        );
    }

    #[test]
    fn known_answer_256_bit() {
        assert_eq!(
            add(
                arr![
                    0x656abd72fb710734,
                    0x73f778aaf6fa5db8,
                    0xbd299753a7677796,
                    0xa66b0d389d95847e
                ],
                arr![
                    0x9f8558a628518867,
                    0xd4ea65d003d71684,
                    0x102b938b8743feb6,
                    0x09208a650f3ebdd3
                ],
            ),
            (
                arr![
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
                arr![
                    0x0452ef05f542441d,
                    0xaf5570eed8e94b15,
                    0x36a80bdf0023b682,
                    0xed52a24135b00a54
                ],
                arr![
                    0x0d650372e90794df,
                    0x601e5b4578511608,
                    0xb57a6a1dfaf8cda9,
                    0x6b77730f65bd9acb
                ],
            ),
            (
                arr![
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

    fn checked<S: ArrayLength>(
        a: GenericArray<u64, S>,
        b: GenericArray<u64, S>,
    ) -> Option<GenericArray<u64, S>> {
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
                checked(arr![a], arr![b]),
                a.checked_add(b).map(|v| arr![v]),
                "{a:#x} + {b:#x}"
            );
        }
    }

    #[test]
    fn checked_adding_zero_is_identity() {
        let x = arr![0x1234, MAX, 0, 0xffff_0000_ffff_0000];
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
            BigUInt::<U4>::zero()
                .checked_add(&big(arr![MAX; U4]))
                .map(|s| s.limbs),
            Some(arr![MAX; U4])
        );
    }

    #[test]
    fn checked_one_plus_one() {
        assert_eq!(
            BigUInt::<U4>::one()
                .checked_add(&BigUInt::one())
                .map(|s| s.limbs),
            Some(arr![2, 0, 0, 0])
        );
    }

    #[test]
    fn checked_carry_between_limbs_is_some() {
        assert_eq!(checked(arr![MAX, 0], arr![1, 0]), Some(arr![0, 1]));
        assert_eq!(
            checked(arr![MAX, MAX, MAX, 0], arr![1, 0, 0, 0]),
            Some(arr![0, 0, 0, 1])
        );
        assert_eq!(
            checked(arr![MAX, MAX, 0], arr![MAX, MAX, 0]),
            Some(arr![MAX - 1, MAX, 1])
        );
    }

    #[test]
    fn checked_largest_non_overflowing_sum_is_some() {
        // (2^255 - 1) + 2^255 = 2^256 - 1
        assert_eq!(
            checked(arr![MAX, MAX, MAX, MAX >> 1], arr![0, 0, 0, 1 << 63]),
            Some(arr![MAX; U4])
        );
        assert_eq!(
            checked(arr![MAX - 7, MAX], arr![7, 0]),
            Some(arr![MAX, MAX])
        );
    }

    #[test]
    fn checked_max_plus_one_is_none_all_sizes() {
        fn check<S: ArrayLength>() {
            assert!(
                big(filled::<S>(MAX)).checked_add(&BigUInt::one()).is_none(),
                "S = {}",
                S::USIZE
            );
            assert!(
                BigUInt::one().checked_add(&big(filled::<S>(MAX))).is_none(),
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
    fn checked_max_plus_max_is_none() {
        assert_eq!(checked(arr![MAX; U4], arr![MAX; U4]), None);
    }

    #[test]
    fn checked_top_limb_overflow_is_none() {
        assert_eq!(
            checked(arr![0, 0, 0, 1 << 63], arr![0, 0, 0, 1 << 63]),
            None
        );
        assert_eq!(checked(arr![0, 0, 0, MAX], arr![0, 0, 0, 1]), None);
    }

    #[test]
    fn checked_overflow_via_rippling_carry_is_none() {
        assert_eq!(checked(arr![MAX, MAX], arr![1, 0]), None);
        assert_eq!(checked(arr![1, 0], arr![MAX, MAX]), None);
    }

    #[test]
    fn checked_known_answer() {
        assert_eq!(
            checked(
                arr![
                    0x656abd72fb710734,
                    0x73f778aaf6fa5db8,
                    0xbd299753a7677796,
                    0xa66b0d389d95847e
                ],
                arr![
                    0x9f8558a628518867,
                    0xd4ea65d003d71684,
                    0x102b938b8743feb6,
                    0x09208a650f3ebdd3
                ],
            ),
            Some(arr![
                0x04f0161923c28f9b,
                0x48e1de7afad1743d,
                0xcd552adf2eab764d,
                0xaf8b979dacd44251
            ])
        );
        assert_eq!(
            checked(
                arr![
                    0x0452ef05f542441d,
                    0xaf5570eed8e94b15,
                    0x36a80bdf0023b682,
                    0xed52a24135b00a54
                ],
                arr![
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

    fn wrapping<S: ArrayLength>(
        a: GenericArray<u64, S>,
        b: GenericArray<u64, S>,
    ) -> GenericArray<u64, S> {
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
            assert_eq!(
                wrapping(arr![a], arr![b]),
                arr![a.wrapping_add(b)],
                "{a:#x} + {b:#x}"
            );
        }
    }

    #[test]
    fn wrapping_zero_plus_zero() {
        assert_eq!(
            BigUInt::<U4>::zero().wrapping_add(&BigUInt::zero()).limbs,
            arr![0; U4]
        );
    }

    #[test]
    fn wrapping_adding_zero_is_identity() {
        let x = arr![0x1234, MAX, 0, 0xffff_0000_ffff_0000];
        assert_eq!(big(x).wrapping_add(&BigUInt::zero()).limbs, x);
        assert_eq!(BigUInt::zero().wrapping_add(&big(x)).limbs, x);
    }

    #[test]
    fn wrapping_one_plus_one() {
        assert_eq!(
            BigUInt::<U4>::one().wrapping_add(&BigUInt::one()).limbs,
            arr![2, 0, 0, 0]
        );
    }

    #[test]
    fn wrapping_without_overflow_equals_plain_sum() {
        assert_eq!(
            wrapping(arr![1, 2, 3, 4], arr![10, 20, 30, 40]),
            arr![11, 22, 33, 44]
        );
        assert_eq!(wrapping(arr![MAX, 0], arr![1, 0]), arr![0, 1]);
        assert_eq!(
            wrapping(arr![MAX, MAX, MAX, 0], arr![1, 0, 0, 0]),
            arr![0, 0, 0, 1]
        );
        assert_eq!(wrapping(arr![MAX, MAX - 1], arr![1, 0]), arr![0, MAX]);
    }

    #[test]
    fn wrapping_is_commutative() {
        let cases = [
            (arr![MAX, 0, MAX, 5], arr![1, MAX, 0, MAX]),
            (arr![MAX; U4], arr![1, 0, 0, 0]),
            (arr![0x1234, MAX, 7, 0], arr![MAX, MAX, MAX, 0]),
        ];
        for (a, b) in cases {
            assert_eq!(wrapping(a, b), wrapping(b, a), "{a:x?} + {b:x?}");
        }
    }

    #[test]
    fn wrapping_max_plus_one_is_zero_all_sizes() {
        fn check<S: ArrayLength>() {
            assert_eq!(
                big(filled::<S>(MAX)).wrapping_add(&BigUInt::one()).limbs,
                filled::<S>(0),
                "S = {}",
                S::USIZE
            );
            assert_eq!(
                BigUInt::one().wrapping_add(&big(filled::<S>(MAX))).limbs,
                filled::<S>(0),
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
    fn wrapping_max_plus_max_all_sizes() {
        fn check<S: ArrayLength>() {
            // 2 * (2^(64S) - 1) mod 2^(64S) = 2^(64S) - 2
            let mut expected = filled::<S>(MAX);
            expected[0] = MAX - 1;
            assert_eq!(
                wrapping(filled::<S>(MAX), filled::<S>(MAX)),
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
    fn wrapping_top_limb_overflow() {
        assert_eq!(
            wrapping(arr![0, 0, 0, 1 << 63], arr![0, 0, 0, 1 << 63]),
            arr![0; U4]
        );
        assert_eq!(
            wrapping(arr![5, 0, 0, MAX], arr![7, 0, 0, 2]),
            arr![12, 0, 0, 1]
        );
    }

    #[test]
    fn wrapping_matches_carrying_add_sum() {
        let cases = [
            (arr![MAX; U4], arr![MAX; U4]),
            (arr![MAX, MAX, MAX, MAX >> 1], arr![0, 0, 0, 1 << 63]),
            (arr![1, 2, 3, 4], arr![MAX, MAX, MAX, MAX]),
            (arr![0, 0, 0, 0], arr![0, 0, 0, 0]),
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
                arr![0x89e7d15f17362f25, 0xe3eff9c0cf44dd3f],
                arr![0xa26b7f62b1852f27, 0x986e86cb0ab8ab67],
            ),
            arr![0x2c5350c1c8bb5e4c, 0x7c5e808bd9fd88a7]
        );
        assert_eq!(
            wrapping(
                arr![
                    0x0452ef05f542441d,
                    0xaf5570eed8e94b15,
                    0x36a80bdf0023b682,
                    0xed52a24135b00a54
                ],
                arr![
                    0x0d650372e90794df,
                    0x601e5b4578511608,
                    0xb57a6a1dfaf8cda9,
                    0x6b77730f65bd9acb
                ],
            ),
            arr![
                0x11b7f278de49d8fc,
                0x0f73cc34513a611d,
                0xec2275fcfb1c842c,
                0x58ca15509b6da51f
            ]
        );
        assert_eq!(
            wrapping(
                arr![
                    0x656abd72fb710734,
                    0x73f778aaf6fa5db8,
                    0xbd299753a7677796,
                    0xa66b0d389d95847e
                ],
                arr![
                    0x9f8558a628518867,
                    0xd4ea65d003d71684,
                    0x102b938b8743feb6,
                    0x09208a650f3ebdd3
                ],
            ),
            arr![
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

    fn sint<S: ArrayLength>(limbs: GenericArray<u64, S>) -> BigInt<S> {
        BigInt { limbs }
    }

    /// Sign-extend an i128 into S limbs.
    fn from_i128<S: ArrayLength>(v: i128) -> GenericArray<u64, S> {
        let fill = if v < 0 { MAX } else { 0 };
        let mut limbs = filled::<S>(fill);
        limbs[0] = v as u64;
        if S::USIZE > 1 {
            limbs[1] = (v >> 64) as u64;
        }
        limbs
    }

    /// Largest positive value: 0x7fff...ffff
    fn smax<S: ArrayLength>() -> GenericArray<u64, S> {
        let mut l = filled::<S>(MAX);
        l[S::USIZE - 1] = MAX >> 1;
        l
    }

    /// Most negative value: 0x8000...0000
    fn smin<S: ArrayLength>() -> GenericArray<u64, S> {
        let mut l = filled::<S>(0);
        l[S::USIZE - 1] = 1 << 63;
        l
    }

    fn sadd<S: ArrayLength>(
        a: GenericArray<u64, S>,
        b: GenericArray<u64, S>,
    ) -> (GenericArray<u64, S>, bool) {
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
                sadd(arr![a as u64], arr![b as u64]),
                (arr![expected as u64], overflow),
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
                sadd(from_i128::<U2>(a), from_i128::<U2>(b)),
                (from_i128::<U2>(expected), overflow),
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
            let exact = sadd_exact::<U4>(a, b);
            assert_eq!(
                sadd(from_i128::<U4>(a), from_i128::<U4>(b)),
                (exact, false),
                "{a} + {b}"
            );
            let exact = sadd_exact::<U8>(a, b);
            assert_eq!(
                sadd(from_i128::<U8>(a), from_i128::<U8>(b)),
                (exact, false),
                "{a} + {b}"
            );
        }
    }

    /// Exact sum of two i128s, sign-extended into S >= 3 limbs.
    fn sadd_exact<S: ArrayLength>(a: i128, b: i128) -> GenericArray<u64, S> {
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
        let zero: BigInt<U4> = BigInt::<U4>::zero().into();
        for x in [
            arr![0x1234, MAX, 0, 7],
            arr![5, 0, 0, 1 << 63],
            smax::<U4>(),
            smin::<U4>(),
            arr![MAX; U4],
        ] {
            let (sum, overflow) = sint(x).carrying_add(&zero);
            assert_eq!((sum.limbs, overflow), (x, false), "{x:x?} + 0");
            let (sum, overflow) = zero.carrying_add(&sint(x));
            assert_eq!((sum.limbs, overflow), (x, false), "0 + {x:x?}");
        }
    }

    #[test]
    fn signed_one_plus_one() {
        let one: BigInt<U4> = BigInt::<U4>::one().into();
        let (sum, overflow) = one.carrying_add(&one);
        assert_eq!((sum.limbs, overflow), (arr![2, 0, 0, 0], false));
    }

    #[test]
    fn signed_minus_one_plus_one_is_zero_all_sizes() {
        fn check<S: ArrayLength>() {
            let one: BigInt<S> = BigInt::<S>::one().into();
            let (sum, overflow) = sint(filled::<S>(MAX)).carrying_add(&one);
            assert_eq!(
                (sum.limbs, overflow),
                (filled::<S>(0), false),
                "S = {}",
                S::USIZE
            );
            let (sum, overflow) = one.carrying_add(&sint(filled::<S>(MAX)));
            assert_eq!(
                (sum.limbs, overflow),
                (filled::<S>(0), false),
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
    fn signed_minus_one_plus_minus_one_is_minus_two_all_sizes() {
        fn check<S: ArrayLength>() {
            let mut expected = filled::<S>(MAX);
            expected[0] = MAX - 1;
            assert_eq!(
                sadd(filled::<S>(MAX), filled::<S>(MAX)),
                (expected, false),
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
    fn signed_max_plus_one_overflows_to_min_all_sizes() {
        fn check<S: ArrayLength>() {
            let one: BigInt<S> = BigInt::<S>::one().into();
            let (sum, overflow) = sint(smax::<S>()).carrying_add(&one);
            assert_eq!(
                (sum.limbs, overflow),
                (smin::<S>(), true),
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
    fn signed_min_plus_minus_one_overflows_to_max_all_sizes() {
        fn check<S: ArrayLength>() {
            assert_eq!(
                sadd(smin::<S>(), filled::<S>(MAX)),
                (smax::<S>(), true),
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
    fn signed_max_plus_max_overflows_all_sizes() {
        fn check<S: ArrayLength>() {
            // 2 * MAX wraps to -2
            let mut expected = filled::<S>(MAX);
            expected[0] = MAX - 1;
            assert_eq!(
                sadd(smax::<S>(), smax::<S>()),
                (expected, true),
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
    fn signed_min_plus_min_overflows_to_zero_all_sizes() {
        fn check<S: ArrayLength>() {
            assert_eq!(
                sadd(smin::<S>(), smin::<S>()),
                (filled::<S>(0), true),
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
    fn signed_mixed_signs_never_overflow() {
        // MAX + MIN = -1
        assert_eq!(sadd(smax::<U4>(), smin::<U4>()), (arr![MAX; U4], false));
        assert_eq!(sadd(smin::<U4>(), smax::<U4>()), (arr![MAX; U4], false));
        // MAX + (-1) = MAX - 1
        let mut expected = smax::<U4>();
        expected[0] = MAX - 1;
        assert_eq!(sadd(smax::<U4>(), arr![MAX; U4]), (expected, false));
        // MIN + 1 = MIN + 1
        let mut expected = smin::<U4>();
        expected[0] = 1;
        assert_eq!(sadd(smin::<U4>(), arr![1, 0, 0, 0]), (expected, false));
    }

    #[test]
    fn signed_carry_between_limbs() {
        // 2^64 - 1 (positive) + 1 = 2^64
        assert_eq!(
            sadd(arr![MAX, 0, 0, 0], arr![1, 0, 0, 0]),
            (arr![0, 1, 0, 0], false)
        );
        // -2^64 + (-1) = -2^64 - 1
        assert_eq!(
            sadd(arr![0, MAX, MAX, MAX], arr![MAX; U4]),
            (arr![MAX, MAX - 1, MAX, MAX], false)
        );
    }

    #[test]
    fn signed_addition_is_commutative() {
        let cases = [
            (smax::<U4>(), arr![1, 0, 0, 0]),
            (smin::<U4>(), arr![MAX; U4]),
            (arr![MAX; U4], arr![MAX; U4]),
            (arr![0x1234, MAX, 7, 1 << 63], arr![MAX, 0, MAX, 0x7000]),
        ];
        for (a, b) in cases {
            assert_eq!(sadd(a, b), sadd(b, a), "{a:x?} + {b:x?}");
        }
    }

    // ======== BigInt::checked_add ========

    fn schecked<S: ArrayLength>(
        a: GenericArray<u64, S>,
        b: GenericArray<u64, S>,
    ) -> Option<GenericArray<u64, S>> {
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
                schecked(arr![a as u64], arr![b as u64]),
                a.checked_add(b).map(|v| arr![v as u64]),
                "{a} + {b}"
            );
        }
    }

    #[test]
    fn signed_checked_two_limbs_matches_i128() {
        for (a, b) in I128_CASES {
            assert_eq!(
                schecked(from_i128::<U2>(a), from_i128::<U2>(b)),
                a.checked_add(b).map(from_i128::<U2>),
                "{a} + {b}"
            );
        }
    }

    #[test]
    fn signed_checked_sign_extended_values_are_some() {
        for (a, b) in I128_CASES {
            assert_eq!(
                schecked(from_i128::<U4>(a), from_i128::<U4>(b)),
                Some(sadd_exact::<U4>(a, b)),
                "{a} + {b}"
            );
        }
    }

    #[test]
    fn signed_checked_adding_zero_is_identity() {
        let zero: BigInt<U4> = BigInt::<U4>::zero().into();
        for x in [
            arr![0x1234, MAX, 0, 7],
            arr![5, 0, 0, 1 << 63],
            smax::<U4>(),
            smin::<U4>(),
            arr![MAX; U4],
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
        let one: BigInt<U4> = BigInt::<U4>::one().into();
        assert_eq!(
            one.checked_add(&one).map(|s| s.limbs),
            Some(arr![2, 0, 0, 0])
        );
    }

    #[test]
    fn signed_checked_non_overflowing_edges_all_sizes() {
        fn check<S: ArrayLength>() {
            let one: BigInt<S> = BigInt::<S>::one().into();
            // -1 + 1 = 0
            assert_eq!(
                sint(filled::<S>(MAX)).checked_add(&one).map(|s| s.limbs),
                Some(filled::<S>(0)),
                "S = {}",
                S::USIZE
            );
            // -1 + -1 = -2
            let mut minus_two = filled::<S>(MAX);
            minus_two[0] = MAX - 1;
            assert_eq!(
                schecked(filled::<S>(MAX), filled::<S>(MAX)),
                Some(minus_two),
                "S = {}",
                S::USIZE
            );
            // MAX + MIN = -1
            assert_eq!(
                schecked(smax::<S>(), smin::<S>()),
                Some(filled::<S>(MAX)),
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
    fn signed_checked_overflow_is_none_all_sizes() {
        fn check<S: ArrayLength>() {
            let one: BigInt<S> = BigInt::<S>::one().into();
            assert!(
                sint(smax::<S>()).checked_add(&one).is_none(),
                "MAX + 1, S = {}",
                S::USIZE
            );
            assert!(
                one.checked_add(&sint(smax::<S>())).is_none(),
                "1 + MAX, S = {}",
                S::USIZE
            );
            assert_eq!(
                schecked(smin::<S>(), filled::<S>(MAX)),
                None,
                "MIN + -1, S = {}",
                S::USIZE
            );
            assert_eq!(
                schecked(smax::<S>(), smax::<S>()),
                None,
                "MAX + MAX, S = {}",
                S::USIZE
            );
            assert_eq!(
                schecked(smin::<S>(), smin::<S>()),
                None,
                "MIN + MIN, S = {}",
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
    fn signed_checked_is_commutative() {
        let cases = [
            (smax::<U4>(), arr![1, 0, 0, 0]),
            (smin::<U4>(), arr![MAX; U4]),
            (arr![MAX; U4], arr![MAX; U4]),
            (arr![0x1234, MAX, 7, 1 << 63], arr![MAX, 0, MAX, 0x7000]),
        ];
        for (a, b) in cases {
            assert_eq!(schecked(a, b), schecked(b, a), "{a:x?} + {b:x?}");
        }
    }

    // ======== BigInt::wrapping_add ========

    fn swrapping<S: ArrayLength>(
        a: GenericArray<u64, S>,
        b: GenericArray<u64, S>,
    ) -> GenericArray<u64, S> {
        sint(a).wrapping_add(&sint(b)).limbs
    }

    #[test]
    fn signed_wrapping_single_limb_matches_i64() {
        for (a, b) in I64_CASES {
            assert_eq!(
                swrapping(arr![a as u64], arr![b as u64]),
                arr![a.wrapping_add(b) as u64],
                "{a} + {b}"
            );
        }
    }

    #[test]
    fn signed_wrapping_two_limbs_matches_i128() {
        for (a, b) in I128_CASES {
            assert_eq!(
                swrapping(from_i128::<U2>(a), from_i128::<U2>(b)),
                from_i128::<U2>(a.wrapping_add(b)),
                "{a} + {b}"
            );
        }
    }

    #[test]
    fn signed_wrapping_sign_extended_values_are_exact() {
        for (a, b) in I128_CASES {
            assert_eq!(
                swrapping(from_i128::<U4>(a), from_i128::<U4>(b)),
                sadd_exact::<U4>(a, b),
                "{a} + {b}"
            );
            assert_eq!(
                swrapping(from_i128::<U8>(a), from_i128::<U8>(b)),
                sadd_exact::<U8>(a, b),
                "{a} + {b}"
            );
        }
    }

    #[test]
    fn signed_wrapping_adding_zero_is_identity() {
        let zero: BigInt<U4> = BigInt::<U4>::zero().into();
        for x in [
            arr![0x1234, MAX, 0, 7],
            arr![5, 0, 0, 1 << 63],
            smax::<U4>(),
            smin::<U4>(),
            arr![MAX; U4],
        ] {
            assert_eq!(sint(x).wrapping_add(&zero).limbs, x, "{x:x?} + 0");
            assert_eq!(zero.wrapping_add(&sint(x)).limbs, x, "0 + {x:x?}");
        }
    }

    #[test]
    fn signed_wrapping_one_plus_one() {
        let one: BigInt<U4> = BigInt::<U4>::one().into();
        assert_eq!(one.wrapping_add(&one).limbs, arr![2, 0, 0, 0]);
    }

    #[test]
    fn signed_wrapping_edges_all_sizes() {
        fn check<S: ArrayLength>() {
            let one: BigInt<S> = BigInt::<S>::one().into();
            let mut minus_two = filled::<S>(MAX);
            minus_two[0] = MAX - 1;
            // -1 + 1 = 0
            assert_eq!(
                sint(filled::<S>(MAX)).wrapping_add(&one).limbs,
                filled::<S>(0),
                "S = {}",
                S::USIZE
            );
            // -1 + -1 = -2
            assert_eq!(
                swrapping(filled::<S>(MAX), filled::<S>(MAX)),
                minus_two,
                "S = {}",
                S::USIZE
            );
            // MAX + MIN = -1
            assert_eq!(
                swrapping(smax::<S>(), smin::<S>()),
                filled::<S>(MAX),
                "S = {}",
                S::USIZE
            );
            // MAX + 1 wraps to MIN
            assert_eq!(
                sint(smax::<S>()).wrapping_add(&one).limbs,
                smin::<S>(),
                "S = {}",
                S::USIZE
            );
            // MIN + -1 wraps to MAX
            assert_eq!(
                swrapping(smin::<S>(), filled::<S>(MAX)),
                smax::<S>(),
                "S = {}",
                S::USIZE
            );
            // MAX + MAX wraps to -2
            assert_eq!(
                swrapping(smax::<S>(), smax::<S>()),
                minus_two,
                "S = {}",
                S::USIZE
            );
            // MIN + MIN wraps to 0
            assert_eq!(
                swrapping(smin::<S>(), smin::<S>()),
                filled::<S>(0),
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
    fn signed_wrapping_is_commutative() {
        let cases = [
            (smax::<U4>(), arr![1, 0, 0, 0]),
            (smin::<U4>(), arr![MAX; U4]),
            (arr![MAX; U4], arr![MAX; U4]),
            (arr![0x1234, MAX, 7, 1 << 63], arr![MAX, 0, MAX, 0x7000]),
        ];
        for (a, b) in cases {
            assert_eq!(swrapping(a, b), swrapping(b, a), "{a:x?} + {b:x?}");
        }
    }

    #[test]
    fn signed_wrapping_matches_unsigned_wrapping() {
        // Two's-complement addition produces the same bits as unsigned addition.
        let cases = [
            (smax::<U4>(), arr![1, 0, 0, 0]),
            (smin::<U4>(), smin::<U4>()),
            (arr![MAX; U4], arr![MAX; U4]),
            (arr![0x1234, MAX, 7, 1 << 63], arr![MAX, 0, MAX, 0x7000]),
        ];
        for (a, b) in cases {
            assert_eq!(swrapping(a, b), wrapping(a, b), "{a:x?} + {b:x?}");
        }
    }

    // ======== BigUInt::wrapping_subtract ========

    fn wsub<S: ArrayLength>(
        a: GenericArray<u64, S>,
        b: GenericArray<u64, S>,
    ) -> GenericArray<u64, S> {
        big(a).wrapping_subtract(&big(b)).limbs
    }

    #[test]
    fn wrapping_subtract_single_limb_matches_u64() {
        let values = [0, 1, 2, 1 << 32, (1 << 63) - 1, 1 << 63, MAX - 1, MAX];
        for a in values {
            for b in values {
                assert_eq!(
                    wsub::<U1>(arr![a], arr![b]),
                    arr![a.wrapping_sub(b)],
                    "{a:#x} - {b:#x}"
                );
            }
        }
    }

    #[test]
    fn wrapping_subtract_two_limbs_matches_u128() {
        // every combination of these as low and high limbs
        let limbs = [0, 1, 2, 1 << 63, MAX - 1, MAX];
        let values: Vec<u128> = limbs
            .iter()
            .flat_map(|&hi| limbs.map(|lo| (hi as u128) << 64 | lo as u128))
            .collect();
        let split = |v: u128| arr![v as u64, (v >> 64) as u64];
        for &a in &values {
            for &b in &values {
                assert_eq!(
                    wsub::<U2>(split(a), split(b)),
                    split(a.wrapping_sub(b)),
                    "{a:#x} - {b:#x}"
                );
            }
        }
    }

    #[test]
    fn wrapping_subtract_zero_and_self_all_sizes() {
        fn check<S: ArrayLength>() {
            let mut x = filled::<S>(0x1234_5678_9abc_def0);
            x[0] = MAX;
            assert_eq!(wsub(x.clone(), filled::<S>(0)), x, "S = {}", S::USIZE);
            assert_eq!(wsub(x.clone(), x), filled::<S>(0), "S = {}", S::USIZE);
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
    fn wrapping_subtract_borrow_ripples_through_every_limb_all_sizes() {
        fn check<S: ArrayLength>() {
            let mut one = filled::<S>(0);
            one[0] = 1;
            // 0 - 1 wraps to all ones
            assert_eq!(
                wsub(filled::<S>(0), one.clone()),
                filled::<S>(MAX),
                "S = {}",
                S::USIZE
            );
            // 2^(64(S-1)) - 1: the top limb is consumed by the borrow
            let mut top = filled::<S>(0);
            top[S::USIZE - 1] = 1;
            let mut expected = filled::<S>(MAX);
            expected[S::USIZE - 1] = 0;
            assert_eq!(wsub(top, one), expected, "S = {}", S::USIZE);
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
    fn wrapping_subtract_borrow_between_limbs() {
        assert_eq!(
            wsub::<U4>(arr![0, 5, 0, 0], arr![1, 0, 0, 0]),
            arr![MAX, 4, 0, 0]
        );
        // borrow into a limb that is itself equal to the subtrahend limb
        assert_eq!(
            wsub::<U4>(arr![0, 7, 9, 0], arr![1, 7, 0, 0]),
            arr![MAX, MAX, 8, 0]
        );
        // incoming borrow on a MAX subtrahend limb
        assert_eq!(
            wsub::<U4>(arr![0, 3, 1, 0], arr![1, MAX, 0, 0]),
            arr![MAX, 3, 0, 0]
        );
    }

    #[test]
    fn wrapping_subtract_undoes_wrapping_add() {
        let cases = [
            (arr![MAX, 0, MAX, 5], arr![1, MAX, 0, MAX]),
            (arr![MAX, MAX, MAX, MAX], arr![1, 0, 0, 0]),
            (arr![0x1234, MAX, 7, 0], arr![MAX, MAX, MAX, 0]),
            (arr![0, 0, 0, 1 << 63], arr![0, 0, 0, 1 << 63]),
        ];
        for (a, b) in cases {
            assert_eq!(wsub::<U4>(wrapping(a, b), b), a, "{a:x?} + {b:x?} - {b:x?}");
        }
    }

    #[test]
    fn wrapping_subtract_known_answer() {
        assert_eq!(
            wsub(
                arr![0x97b750923ceb3ffd, 0x216363698b529b4a],
                arr![0xea7b5bf55eb561a4, 0x795b929e9a9a80fd]
            ),
            arr![0xad3bf49cde35de59, 0xa807d0caf0b81a4c]
        );
        assert_eq!(
            wsub(
                arr![0xea7b5bf55eb561a4, 0x795b929e9a9a80fd],
                arr![0x97b750923ceb3ffd, 0x216363698b529b4a]
            ),
            arr![0x52c40b6321ca21a7, 0x57f82f350f47e5b3]
        );
        assert_eq!(
            wsub(
                arr![
                    0x94b2b8fda02f34a6,
                    0x9b08923d10c67fd9,
                    0xe8a8529f035efa25,
                    0x781f9c58d6645fa9
                ],
                arr![
                    0x8d0038ec42650644,
                    0x311624273bfd1d33,
                    0xb7970386fee29476,
                    0x8a7d43b578633074
                ]
            ),
            arr![
                0x07b280115dca2e62,
                0x69f26e15d4c962a6,
                0x31114f18047c65af,
                0xeda258a35e012f35
            ]
        );
        assert_eq!(
            wsub(
                arr![
                    0x8d0038ec42650644,
                    0x311624273bfd1d33,
                    0xb7970386fee29476,
                    0x8a7d43b578633074
                ],
                arr![
                    0x94b2b8fda02f34a6,
                    0x9b08923d10c67fd9,
                    0xe8a8529f035efa25,
                    0x781f9c58d6645fa9
                ]
            ),
            arr![
                0xf84d7feea235d19e,
                0x960d91ea2b369d59,
                0xceeeb0e7fb839a50,
                0x125da75ca1fed0ca
            ]
        );
        assert_eq!(
            wsub(
                arr![
                    0x8cb4a0d7d6225675,
                    0x65aa9c8279f248b0,
                    0xdc6bf1e1a399f82a,
                    0x3b5f3d86268ecc45
                ],
                arr![
                    0x26d0b944a2863a7f,
                    0xed038db4de383784,
                    0x63d2e49085ef3430,
                    0x03e0a813bdc2ae99
                ]
            ),
            arr![
                0x65e3e793339c1bf6,
                0x78a70ecd9bba112c,
                0x78990d511daac3f9,
                0x377e957268cc1dac
            ]
        );
        assert_eq!(
            wsub(
                arr![
                    0x26d0b944a2863a7f,
                    0xed038db4de383784,
                    0x63d2e49085ef3430,
                    0x03e0a813bdc2ae99
                ],
                arr![
                    0x8cb4a0d7d6225675,
                    0x65aa9c8279f248b0,
                    0xdc6bf1e1a399f82a,
                    0x3b5f3d86268ecc45
                ]
            ),
            arr![
                0x9a1c186ccc63e40a,
                0x8758f1326445eed3,
                0x8766f2aee2553c06,
                0xc8816a8d9733e253
            ]
        );
        assert_eq!(
            wsub(
                arr![
                    0xc6f8da3eabe19f58,
                    0x28ce6f2410645d51,
                    0xf51e8722c21b6092,
                    0x0af438d297524d6a,
                    0xc7b317d94d1fe09f,
                    0xd2d5844307f062ce,
                    0x44f9794cdd933160,
                    0x9841811779061596
                ],
                arr![
                    0xeb8f624fb804d820,
                    0x633a50eee0f9e038,
                    0xc9c18070b6d13089,
                    0x6d4b9adbebcd1f5e,
                    0xba6676b3651c5253,
                    0x93b05a04cd085b71,
                    0xf6ced90a71d2af72,
                    0x2257989fef829c88
                ]
            ),
            arr![
                0xdb6977eef3dcc738,
                0xc5941e352f6a7d18,
                0x2b5d06b20b4a3008,
                0x9da89df6ab852e0c,
                0x0d4ca125e8038e4b,
                0x3f252a3e3ae8075d,
                0x4e2aa0426bc081ee,
                0x75e9e8778983790d
            ]
        );
        assert_eq!(
            wsub(
                arr![
                    0xeb8f624fb804d820,
                    0x633a50eee0f9e038,
                    0xc9c18070b6d13089,
                    0x6d4b9adbebcd1f5e,
                    0xba6676b3651c5253,
                    0x93b05a04cd085b71,
                    0xf6ced90a71d2af72,
                    0x2257989fef829c88
                ],
                arr![
                    0xc6f8da3eabe19f58,
                    0x28ce6f2410645d51,
                    0xf51e8722c21b6092,
                    0x0af438d297524d6a,
                    0xc7b317d94d1fe09f,
                    0xd2d5844307f062ce,
                    0x44f9794cdd933160,
                    0x9841811779061596
                ]
            ),
            arr![
                0x249688110c2338c8,
                0x3a6be1cad09582e7,
                0xd4a2f94df4b5cff7,
                0x62576209547ad1f3,
                0xf2b35eda17fc71b4,
                0xc0dad5c1c517f8a2,
                0xb1d55fbd943f7e11,
                0x8a161788767c86f2
            ]
        );
    }
}
