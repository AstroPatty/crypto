use std::ops::{Add, Div};

use generic_array::typenum::U2;
use generic_array::{ArrayLength, GenericArray};
use rand::{Rng, RngExt};

use crate::bigint::{BigUInt, Double};
use crate::exp::mod_exp;

pub fn generate_prime<S: ArrayLength + Add + Div<U2>>() -> BigUInt<S>
where
    Double<S>: ArrayLength,
{
    let mut limbs: GenericArray<u64, S> = GenericArray::default();
    let mut rng = rand::rng();
    let len = limbs.len();
    limbs[0] = rng.random::<u64>() | 1;
    for i in 1..len - 1 {
        limbs[i] = rng.random()
    }
    limbs[len - 1] = rng.random_range((1 << 63)..u64::MAX);
    let mut result = BigUInt { limbs };
    while !miller_rabin_test(&result) {
        result = result.wrapping_add(&2.into());
    }
    result
}

pub(crate) fn miller_rabin_test<S: ArrayLength + Add + Div<U2>>(val: &BigUInt<S>) -> bool
where
    Double<S>: ArrayLength,
{
    let nrounds = 10;
    if !val.get_bit(0).unwrap() {
        return false;
    }
    let n1 = val.wrapping_subtract(&BigUInt::one());

    let mut d = n1.clone().bit_shift_right();
    let mut s = 1;
    while !d.get_bit(0).unwrap() {
        s += 1;
        d = d.bit_shift_right();
    }

    for _ in 0..nrounds {
        let base = miller_rabin_base(&val);
        let mut rem = mod_exp(&base, &d, val);

        let mut pass = false;
        for i in 0..s {
            if rem.eq(&n1) {
                pass = true;
                break;
            }
            if i == 0 && rem.eq(&1.into()) {
                pass = true;
                break;
            }
            rem = mod_exp(&rem, &2.into(), &val);
        }
        if !pass {
            return false;
        }
    }
    true
}

fn miller_rabin_base<S: ArrayLength>(val: &BigUInt<S>) -> BigUInt<S> {
    let mut limbs: GenericArray<u64, S> = GenericArray::default();
    let mut rng = rand::rng();
    let mut leq = true;
    for (i, &limb) in val.limbs[0..limbs.len() - 1].iter().enumerate().rev() {
        if leq {
            limbs[i] = rng.random_range(0..=limb);
            leq = limbs[i] == limb;
        } else {
            limbs[i] = rng.random()
        };
    }
    limbs[0] = if leq {
        rng.random_range(0..=val.limbs[0] - 2)
    } else {
        rng.random()
    };
    BigUInt { limbs }
}

mod tests {
    use super::*;
    use generic_array::{arr, typenum::U16};

    #[test]
    fn test_known() {
        let p128_limbs: GenericArray<u64, _> = arr![0, 0, 1, 0];
        let p127_limbs: GenericArray<u64, _> = arr![0, 1 << 63, 0, 0];
        let a = (BigUInt { limbs: p128_limbs }).wrapping_subtract(&159.into());
        let b = (BigUInt { limbs: p127_limbs }).wrapping_subtract(&BigUInt::one());
        assert!(miller_rabin_test(&a));
        assert!(miller_rabin_test(&b));
    }
    #[test]
    fn test_gen_prime() {
        let result = generate_prime(U16::new());
        assert!(miller_rabin_test(&result));
    }
}
