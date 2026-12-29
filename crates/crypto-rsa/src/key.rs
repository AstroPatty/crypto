use std::ops::{Add, Div, Sub};

use crypto_bigint::bigint::{BigUInt, Double, Half};
use crypto_bigint::exp::mod_exp;
use crypto_bigint::primes::generate_prime;
use generic_array::ArrayLength;
use generic_array::typenum::U2;

struct Key<S: ArrayLength> {
    pub(crate) modulus: BigUInt<S>,
    pub(crate) e: u64,
    pub(crate) sec_exp: BigUInt<S>,
}

impl<S: ArrayLength + Add + Div<U2>> Key<S>
where
    Double<S>: ArrayLength,
{
    fn encrypt(&self, msg: &BigUInt<S>) -> BigUInt<S> {
        mod_exp(msg, &self.e.into(), &self.modulus)
    }
    fn decrypt(&self, msg: &BigUInt<S>) -> BigUInt<S> {
        mod_exp(msg, &self.sec_exp, &self.modulus)
    }
}

pub fn generate_key<P: ArrayLength + Div<U2> + Add>() -> Key<Double<P>>
where
    Double<P>: ArrayLength,
{
    let p = generate_prime::<P>();
    let q = generate_prime::<P>();
    let m = p.widening_mul(&q);
    let lambda = p
        .wrapping_subtract(&BigUInt::one())
        .widening_mul(&q.wrapping_subtract(&BigUInt::one()));
    let e = 65537;
    let (quot, rem) = lambda.divide(e);
    if let Some(inv) = multiplicative_inverse(rem, e) {
        let k = e - inv;
        let r = (k * rem + 1) / e;
        let d = quot.truncating_mul(&k.into()).wrapping_add(&r.into());
        return Key {
            modulus: m,
            e: e,
            sec_exp: d,
        };
    }
    generate_key::<P>()
}

fn multiplicative_inverse(a: u64, div: u64) -> Option<u64> {
    let mut r1 = div;
    let mut r2 = a;
    let mut t1: i128 = 0;
    let mut t2: i128 = 1;
    while r2 != 0 {
        let q = r1 / r2;
        let r = r1 % r2;
        let t = t1 - t2 * (q as i128);
        (r1, r2) = (r2, r);
        (t1, t2) = (t2, t);
    }
    if r1 != 1 {
        return None;
    }
    if t1 < 0 {
        t1 += div as i128;
    }
    return Some(t1 as u64);
}

#[cfg(test)]
mod tests {
    use generic_array::typenum::{U1, U8, U16};

    use super::*;

    #[test]
    fn test_multiplicative_inverse() {
        let result = multiplicative_inverse(11, 26).unwrap();
        assert_eq!(result, 19);
    }

    #[test]
    fn test_encrypt_round_trip() {
        let key = generate_key::<U8>();
        let mut message = BigUInt::<U16>::random();
        message.limbs[15] = message.limbs[15] & ((2 << 15) - 1);

        let c = key.encrypt(&message);
        let de = key.decrypt(&c);
        println!("{:?}", message.limbs);
        assert!(de.eq(&message));
    }

    #[test]
    fn test_encrypt_round_trip_small() {
        let key = Key {
            modulus: BigUInt::<U2>::from(3233),
            e: 17,
            sec_exp: BigUInt::<U2>::from(413),
        };
        let msg = BigUInt::<U2>::from(65);
        let c = key.encrypt(&msg);
        assert!(c.eq(&2790.into()));
        let de = key.decrypt(&c);
        assert!(de.eq(&msg));
    }
}
