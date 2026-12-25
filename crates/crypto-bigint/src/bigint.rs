use std::ptr;

#[derive(Copy, Clone, Debug)]
pub(crate) struct BigUInt<const S: usize> {
    pub(crate) limbs: [u64; S], // least -> most significant
}
#[derive(Copy, Clone, Debug)]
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
    pub(crate) fn widen<const O: usize>(&self) -> Option<BigUInt<O>> {
        let mut output = BigUInt::<O>::zero();
        if ((output.nwords() % 2) != 0) || output.nwords() <= self.nwords() {
            return None;
        }

        unsafe {
            let src_ptr = self.limbs.as_ptr();
            let dst_ptr = output.limbs.as_mut_ptr();
            ptr::copy_nonoverlapping(src_ptr, dst_ptr, self.nwords());
        }
        Some(output)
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
    pub(crate) fn zero() -> BigInt<S> {
        let limbs: [u64; S] = [0; S];
        return BigInt { limbs };
    }
    pub(crate) fn one() -> BigInt<S> {
        let mut limbs: [u64; S] = [0; S];
        limbs[0] = 1;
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
    pub(crate) fn extend<const O: usize>(&self) -> Option<BigInt<O>> {
        let mut output = BigInt::<O>::zero();
        if ((output.nwords() % 2) != 0) || output.nwords() <= self.nwords() {
            return None;
        }

        unsafe {
            let src_ptr = self.limbs.as_ptr();
            let dst_ptr = output.limbs.as_mut_ptr();
            ptr::copy_nonoverlapping(src_ptr, dst_ptr, self.nwords());
        }
        if self.is_negative() {
            for i in (self.nwords()..output.nwords()) {
                output.limbs[i] = u64::MAX;
            }
        }
        Some(output)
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
