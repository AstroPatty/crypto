use generic_array::sequence::GenericSequence;
use generic_array::typenum::{Quot, Sum, U2, U4, U8, U16, U32, U64};
use generic_array::{ArrayLength, GenericArray};
use rand::{Rng, RngExt};
use std::ops::{Add, Div, Sub};
use std::ptr;

pub type Double<S> = Sum<S, S>;
pub type Half<S> = Quot<S, U2>;
pub type UInt128 = BigUInt<U2>;
pub type UInt256 = BigUInt<U4>;
pub type UInt512 = BigUInt<U8>;
pub type UInt1024 = BigUInt<U16>;
pub type UInt2048 = BigUInt<U32>;
pub type UInt4096 = BigUInt<U64>;

pub type Int128 = BigInt<U2>;
pub type Int256 = BigInt<U4>;
pub type Int512 = BigInt<U8>;
pub type Int1024 = BigInt<U16>;
pub type Int2048 = BigInt<U32>;
pub type Int4096 = BigInt<U64>;

#[derive(Clone, Debug)]
pub struct BigUInt<S: ArrayLength> {
    pub limbs: GenericArray<u64, S>,
}
#[derive(Clone, Debug)]
pub struct BigInt<S: ArrayLength> {
    pub limbs: GenericArray<u64, S>, // least -> most significant
}

impl<S: ArrayLength> BigUInt<S> {
    pub fn zero() -> BigUInt<S> {
        let limbs = GenericArray::default();
        return BigUInt { limbs };
    }
    pub fn one() -> BigUInt<S> {
        let mut limbs = GenericArray::default();
        limbs[0] = 1;
        return BigUInt { limbs };
    }
    pub fn random() -> BigUInt<S> {
        let mut limbs = GenericArray::<u64, S>::default();
        let mut rng = rand::rng();
        let len = limbs.len();
        for i in 0..len {
            limbs[i] = rng.random();
        }
        BigUInt { limbs }
    }
    pub fn gte(&self, other: &BigUInt<S>) -> bool {
        for (i, &lhs_limb) in self.limbs.iter().enumerate().rev() {
            let rhs_limb = other.limbs[i];
            if lhs_limb > rhs_limb {
                return true;
            } else if rhs_limb > lhs_limb {
                return false;
            }
        }
        return true;
    }
    pub fn to_be_bytes(&self) -> Box<[u8]> {
        self.limbs
            .iter()
            .rev()
            .flat_map(|&limb| limb.to_be_bytes())
            .collect()
    }
    pub fn from_be_bytes(bytes: &[u8]) -> Option<Self> {
        if bytes.len() != S::to_usize() * 8 {
            return None;
        }
        let (chunks, _) = bytes.as_chunks::<8>();

        let vals: Vec<u64> = chunks
            .iter()
            .rev()
            .map(|&byte| u64::from_be_bytes(byte))
            .collect();
        let mut limbs: GenericArray<u64, S> = GenericArray::default();
        limbs.copy_from_slice(&vals.as_slice());
        Some(Self { limbs })
    }

    pub fn bits(&self) -> impl DoubleEndedIterator<Item = bool> {
        self.limbs
            .iter()
            .flat_map(|&limb| (0..64).map(move |bitnum| ((limb >> bitnum) & 1) == 1))
    }
    pub fn eq(&self, other: &BigUInt<S>) -> bool {
        self.limbs == other.limbs
    }

    pub fn shift_right_one(&self) -> BigUInt<S> {
        let len = self.limbs.len();
        let mut limbs: GenericArray<u64, S> = GenericArray::default();
        limbs.as_mut_slice()[0..len - 1].copy_from_slice(&self.limbs[1..]);
        BigUInt { limbs }
    }
    pub fn bit_shift_left(&self) -> BigUInt<S> {
        let mut carry: u64 = 0;
        let mut output: GenericArray<u64, S> = GenericArray::default();
        for (i, &limb) in self.limbs.iter().enumerate() {
            output[i] = (limb << 1) + carry;
            carry = ((limb >> 63) == 1) as u64;
        }
        BigUInt { limbs: output }
    }
    pub fn bit_shift_right(&self) -> BigUInt<S> {
        let mut carry: bool = false;
        let mut output: GenericArray<u64, S> = GenericArray::default();
        for (i, &limb) in self.limbs.iter().enumerate().rev() {
            output[i] = limb >> 1;
            if carry {
                output[i] = output[i] | (1 << 63);
            }
            carry = (limb & 1) == 1
        }
        BigUInt { limbs: output }
    }

    pub fn nbits(&self) -> usize {
        return self.limbs.len() * 64;
    }
    pub fn nwords(&self) -> usize {
        return self.limbs.len();
    }
    pub fn mod_2rn(&self, power: usize) -> Self {
        let limb_index = power / 64;
        let bit_index = power % 64;
        let mut limbs: GenericArray<u64, S> = GenericArray::default();
        for (i, &val) in self.limbs.iter().enumerate() {
            if i != limb_index {
                limbs[i] = val;
                continue;
            }
            let mask = (1 << bit_index) - 1;
            limbs[i] = val & mask;
            break;
        }
        BigUInt { limbs }
    }
    pub fn negate(&self) -> Option<BigInt<S>> {
        if self.get_bit(self.limbs.len() * 64 - 1).unwrap() {
            return None;
        }
        let mut output: BigInt<S> = BigInt::negative_one();
        for (i, limb) in self.limbs.iter().enumerate() {
            output.limbs[i] ^= limb;
        }
        output.checked_add(&BigInt::<S>::one())
    }

    pub fn get_bit(&self, bitnum: usize) -> Option<bool> {
        let limbnum = bitnum / 64;
        if limbnum >= self.nwords() {
            return None;
        }
        let bitnum = bitnum % 64;
        let limb = self.limbs[limbnum];
        let bit = (limb >> bitnum) & 1;
        return Some(bit == 1);
    }
}
impl<S: ArrayLength> BigInt<S> {
    pub fn zero() -> BigInt<S> {
        let limbs = GenericArray::default();
        return BigInt { limbs };
    }
    pub fn one() -> BigInt<S> {
        let mut limbs = GenericArray::default();
        limbs[0] = 1;
        return BigInt { limbs };
    }
    pub fn negative_one() -> BigInt<S> {
        let limbs = GenericArray::generate(|_| u64::MAX);
        return BigInt { limbs };
    }
    pub fn nbits(&self) -> usize {
        return self.limbs.len() * 64;
    }
    pub fn nwords(&self) -> usize {
        return self.limbs.len();
    }
    pub fn is_negative(&self) -> bool {
        (self.limbs[self.nwords() - 1] >> 63) == 1
    }
    pub fn negate(&self) -> Option<BigInt<S>> {
        let self_uint: BigUInt<S> = self.clone().into();
        self_uint.negate()
    }

    pub fn get_bit(&self, bitnum: usize) -> Option<bool> {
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
    pub fn widen(&self) -> BigUInt<Double<S>>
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
impl<S: ArrayLength + Div<U2>> BigUInt<S> {
    pub fn truncate_from(wide: &BigUInt<Double<S>>) -> BigUInt<S>
    where
        S: Add,
        Double<S>: ArrayLength,
    {
        let mut output = BigUInt::<S>::zero();
        for i in 0..wide.limbs.len() / 2 {
            output.limbs[i] = wide.limbs[i];
        }
        output
    }
}

impl<S: ArrayLength + Add> BigInt<S> {
    pub fn extend(&self) -> BigInt<Double<S>>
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

    // ======== BigUInt::gte ========

    fn gte<S: ArrayLength>(a: GenericArray<u64, S>, b: GenericArray<u64, S>) -> bool {
        BigUInt { limbs: a }.gte(&BigUInt { limbs: b })
    }

    #[test]
    fn gte_single_limb_matches_u64() {
        let values = [0, 1, 2, 1 << 32, (1 << 63) - 1, 1 << 63, MAX - 1, MAX];
        for a in values {
            for b in values {
                assert_eq!(gte::<U1>(arr![a], arr![b]), a >= b, "{a:#x} >= {b:#x}");
            }
        }
    }

    #[test]
    fn gte_two_limbs_matches_u128() {
        // every combination of these as low and high limbs
        let limbs = [0, 1, 2, 1 << 63, MAX - 1, MAX];
        let values: Vec<u128> = limbs
            .iter()
            .flat_map(|&hi| limbs.map(|lo| (hi as u128) << 64 | lo as u128))
            .collect();
        let split = |v: u128| arr![v as u64, (v >> 64) as u64];
        for &a in &values {
            for &b in &values {
                assert_eq!(gte::<U2>(split(a), split(b)), a >= b, "{a:#x} >= {b:#x}");
            }
        }
    }

    #[test]
    fn gte_is_true_for_equal_values_all_sizes() {
        fn check<S: ArrayLength>() {
            for value in [0, 1, 1 << 63, MAX] {
                assert!(
                    gte(filled::<S>(value), filled::<S>(value)),
                    "value = {value:#x}, S = {}",
                    S::USIZE
                );
            }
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
    fn gte_detects_a_difference_in_any_single_limb_all_sizes() {
        fn check<S: ArrayLength>() {
            let base = filled::<S>(5);
            for i in 0..S::USIZE {
                let mut bigger = base.clone();
                bigger[i] += 1;
                assert!(
                    gte(bigger.clone(), base.clone()),
                    "limb {i}, S = {}",
                    S::USIZE
                );
                assert!(!gte(base.clone(), bigger), "limb {i}, S = {}", S::USIZE);
            }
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
    fn test_bit_shift_right() {
        let limbs: GenericArray<u64, _> = arr![0, 1];
        let val = BigUInt { limbs };
        let res = val.bit_shift_right().limbs;
        assert_eq!(res, arr![1 << 63, 0]);
    }

    #[test]
    fn gte_higher_limb_outweighs_all_lower_limbs() {
        fn check<S: ArrayLength>() {
            // 2^(64i) against 2^(64i) - 1
            for i in 1..S::USIZE {
                let mut high = filled::<S>(0);
                high[i] = 1;
                let mut low = filled::<S>(0);
                low[..i].fill(MAX);
                assert!(gte(high.clone(), low.clone()), "limb {i}, S = {}", S::USIZE);
                assert!(!gte(low, high), "limb {i}, S = {}", S::USIZE);
            }
        }
        check::<U2>();
        check::<U4>();
        check::<U8>();
        check::<U16>();
        check::<U32>();
        check::<U64>();
    }

    #[test]
    fn gte_most_significant_differing_limb_decides() {
        let cases = [
            (arr![0, 0, 0, 1], arr![MAX, MAX, MAX, 0]),
            (arr![0, 0, 2, 7], arr![MAX, MAX, 1, 7]),
            (arr![0, 9, 3, 7], arr![MAX, 8, 3, 7]),
            (arr![1, MAX, 0, 1 << 63], arr![MAX, 0, MAX, (1 << 63) - 1]),
        ];
        for (big, small) in cases {
            assert!(gte::<U4>(big, small), "{big:x?} >= {small:x?}");
            assert!(!gte::<U4>(small, big), "{small:x?} >= {big:x?}");
        }
    }

    #[test]
    fn gte_zero_and_max() {
        let zero = BigUInt::<U4>::zero();
        let one = BigUInt::<U4>::one();
        let max = BigUInt::<U4> { limbs: filled(MAX) };
        assert!(one.gte(&zero));
        assert!(max.gte(&one));
        assert!(max.gte(&zero));
        assert!(!zero.gte(&one));
        assert!(!one.gte(&max));
        assert!(!zero.gte(&max));
        assert!(zero.gte(&zero));
        assert!(one.gte(&one));
        assert!(max.gte(&max));
    }
}
