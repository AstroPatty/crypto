use crate::bigint::BigUInt;

impl<const S: usize> BigUInt<S> {
    pub(crate) fn get_last_limb(&self) -> BigUInt<S> {
        let mut limbs = [0; S];
        limbs[0] = self.limbs[0];
        return BigUInt { limbs };
    }
}

fn get_inverse<const S: usize>(n: &BigUInt<S>) -> u64 {
    todo!();
}
