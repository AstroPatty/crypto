use generic_array::sequence::GenericSequence;
use generic_array::typenum::{Prod, Sum, U2};
use generic_array::{ArrayLength, GenericArray};
use std::ops::Add;
use std::ptr;

pub(crate) type Double<S> = Sum<S, S>;

#[derive(Clone, Debug)]
pub(crate) struct BigUInt<S: ArrayLength> {
    pub(crate) limbs: GenericArray<u64, S>,
}
#[derive(Clone, Debug)]
pub(crate) struct BigInt<S: ArrayLength> {
    pub(crate) limbs: GenericArray<u64, S>, // least -> most significant
}

impl<S: ArrayLength> BigUInt<S> {
    pub(crate) fn zero() -> BigUInt<S> {
        let limbs = GenericArray::default();
        return BigUInt { limbs };
    }
    pub(crate) fn one() -> BigUInt<S> {
        let mut limbs = GenericArray::default();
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
impl<S: ArrayLength> BigInt<S> {
    pub(crate) fn zero() -> BigInt<S> {
        let limbs = GenericArray::default();
        return BigInt { limbs };
    }
    pub(crate) fn one() -> BigInt<S> {
        let mut limbs = GenericArray::default();
        limbs[0] = 1;
        return BigInt { limbs };
    }
    pub(crate) fn negative_one() -> BigInt<S> {
        let limbs = GenericArray::generate(|_| u64::MAX);
        return BigInt { limbs };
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
impl<S: ArrayLength + Add> BigUInt<S> {
    pub(crate) fn widen(&self) -> BigUInt<Double<S>>
    where
        Double<S>: ArrayLength,
    {
        let mut output = BigUInt::<Double<S>>::zero();

        unsafe {
            let src_ptr = self.limbs.as_ptr();
            let dst_ptr = output.limbs.as_mut_ptr();
            ptr::copy_nonoverlapping(src_ptr, dst_ptr, self.nwords());
        }
        output
    }
}

impl<S: ArrayLength + Add> BigInt<S> {
    pub(crate) fn extend(&self) -> BigInt<Double<S>>
    where
        Double<S>: ArrayLength,
    {
        let mut output = BigInt::<Double<S>>::zero();

        unsafe {
            let src_ptr = self.limbs.as_ptr();
            let dst_ptr = output.limbs.as_mut_ptr();
            ptr::copy_nonoverlapping(src_ptr, dst_ptr, self.nwords());
        }
        if self.is_negative() {
            for i in self.nwords()..output.nwords() {
                output.limbs[i] = u64::MAX;
            }
        }
        output
    }
}

impl<S: ArrayLength> From<BigUInt<S>> for BigInt<S> {
    fn from(value: BigUInt<S>) -> BigInt<S> {
        BigInt { limbs: value.limbs }
    }
}
impl<S: ArrayLength> From<BigInt<S>> for BigUInt<S> {
    fn from(value: BigInt<S>) -> BigUInt<S> {
        BigUInt { limbs: value.limbs }
    }
}

impl<S: ArrayLength> From<u64> for BigUInt<S> {
    fn from(val: u64) -> BigUInt<S> {
        let mut result = BigUInt::<S>::zero();
        result.limbs[0] = val;
        result
    }
}

impl<S: ArrayLength> From<i64> for BigInt<S> {
    fn from(val: i64) -> BigInt<S> {
        let mut result = if val >= 0 {
            BigInt::zero()
        } else {
            BigInt::negative_one()
        };
        result.limbs[0] = val as u64;
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use generic_array::arr;
    use generic_array::typenum::{U1, U2, U4, U8, U16, U32, U64};

    const MAX: u64 = u64::MAX;

    fn filled<S: ArrayLength>(value: u64) -> GenericArray<u64, S> {
        GenericArray::generate(|_| value)
    }

    // ======== From<u64> for BigUInt ========

    #[test]
    fn uint_from_u64_puts_value_in_low_limb() {
        for v in [0u64, 1, 2, 0x1234_5678_9abc_def0, 1 << 63, MAX] {
            let x: BigUInt<U4> = v.into();
            assert_eq!(x.limbs, arr![v, 0, 0, 0], "{v:#x}");
        }
    }

    #[test]
    fn uint_from_u64_zero_and_one_match_constructors() {
        assert_eq!(BigUInt::<U4>::from(0u64).limbs, BigUInt::<U4>::zero().limbs);
        assert_eq!(BigUInt::<U4>::from(1u64).limbs, BigUInt::<U4>::one().limbs);
    }

    #[test]
    fn uint_from_u64_high_limbs_are_zero_all_sizes() {
        fn check<S: ArrayLength>() {
            let x = BigUInt::<S>::from(MAX);
            let mut expected = filled::<S>(0);
            expected[0] = MAX;
            assert_eq!(x.limbs, expected, "S = {}", S::USIZE);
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
    fn uint_from_u64_top_bit_does_not_extend() {
        // Unsigned: a set top bit must not fill the upper limbs.
        let x = BigUInt::<U4>::from(1u64 << 63);
        assert_eq!(x.limbs, arr![1 << 63, 0, 0, 0]);
    }

    // ======== From<i64> for BigInt ========

    #[test]
    fn int_from_non_negative_i64() {
        for v in [0i64, 1, 2, 0x1234_5678_9abc_def0, i64::MAX] {
            let x: BigInt<U4> = v.into();
            assert_eq!(x.limbs, arr![v as u64, 0, 0, 0], "{v}");
            assert!(!x.is_negative(), "{v}");
        }
    }

    #[test]
    fn int_from_negative_i64_sign_extends() {
        for v in [-1i64, -2, -0x1234_5678_9abc_def0, i64::MIN + 1, i64::MIN] {
            let x: BigInt<U4> = v.into();
            assert_eq!(x.limbs, arr![v as u64, MAX, MAX, MAX], "{v}");
            assert!(x.is_negative(), "{v}");
        }
    }

    #[test]
    fn int_from_i64_zero_and_one_match_constructors() {
        assert_eq!(BigInt::<U4>::from(0i64).limbs, BigInt::<U4>::zero().limbs);
        assert_eq!(BigInt::<U4>::from(1i64).limbs, BigInt::<U4>::one().limbs);
    }

    #[test]
    fn int_from_minus_one_is_all_ones_all_sizes() {
        fn check<S: ArrayLength>() {
            assert_eq!(
                BigInt::<S>::from(-1i64).limbs,
                filled::<S>(MAX),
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
    fn int_from_i64_extremes_all_sizes() {
        fn check<S: ArrayLength>() {
            let mut expected = filled::<S>(0);
            expected[0] = i64::MAX as u64;
            assert_eq!(
                BigInt::<S>::from(i64::MAX).limbs,
                expected,
                "MAX, S = {}",
                S::USIZE
            );

            let mut expected = filled::<S>(MAX);
            expected[0] = i64::MIN as u64;
            assert_eq!(
                BigInt::<S>::from(i64::MIN).limbs,
                expected,
                "MIN, S = {}",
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
    fn int_from_i64_two_limbs_matches_i128() {
        for v in [
            0i64,
            1,
            -1,
            42,
            -42,
            i64::MAX,
            i64::MIN,
            -0x0fed_cba9_8765_4321,
        ] {
            let wide = v as i128;
            let x = BigInt::<U2>::from(v);
            assert_eq!(x.limbs, arr![wide as u64, (wide >> 64) as u64], "{v}");
        }
    }

    #[test]
    fn int_from_i64_single_limb_round_trips() {
        for v in [0i64, 1, -1, i64::MAX, i64::MIN, -0x0fed_cba9_8765_4321] {
            assert_eq!(BigInt::<U1>::from(v).limbs[0] as i64, v, "{v}");
        }
    }
}
