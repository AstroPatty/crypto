use std::ops::{Add, Div};

use generic_array::{ArrayLength, GenericArray, typenum::U2};

use crate::bigint::{BigUInt, Double};

pub(crate) fn mod_exp<S: ArrayLength + Add + Div<U2>>(
    base: &BigUInt<S>,
    exp: &BigUInt<S>,
    div: &BigUInt<S>,
) -> BigUInt<S>
where
    Double<S>: ArrayLength,
{
    if !div.get_bit(0).unwrap() {
        todo!("Modular exponentiation is only supported for odd exponents");
    }

    let logr = get_logr(div);
    let divp = get_divp(div.limbs[0]);
    let r2mod = get_r2mod(logr, div);
    let basemont = reduce(&base.widening_mul(&r2mod), div, divp);
    let mut resultmont = reduce(&r2mod.widen(), div, divp);
    for bit in exp.bits().rev() {
        resultmont = reduce(&resultmont.widening_mul(&resultmont), div, divp);
        if bit {
            resultmont = reduce(&resultmont.widening_mul(&basemont), div, divp)
        }
    }
    reduce(&resultmont.widen(), div, divp)
}

pub(crate) fn get_logr<S: ArrayLength>(div: &BigUInt<S>) -> u64 {
    for (i, &limb) in div.limbs.iter().enumerate().rev() {
        if limb != 0 {
            return ((i + 1) * 64) as u64;
        }
    }
    return 0;
}
fn get_divp(limb0: u64) -> u64 {
    let mut guess = limb0;
    for _ in 0..5 {
        guess = guess.wrapping_mul(2u64.wrapping_sub(limb0.wrapping_mul(guess)));
    }
    guess.wrapping_neg()
}

fn get_r2mod<S: ArrayLength + Add>(logr: u64, m: &BigUInt<S>) -> BigUInt<S>
where
    Double<S>: ArrayLength,
{
    let mut r2: BigUInt<Double<S>> = BigUInt::one();
    let mw = m.widen();
    for _ in 0..2 * logr {
        r2 = r2.bit_shift_left();
        if r2.gte(&mw) {
            r2 = r2.wrapping_subtract(&mw);
        }
    }

    let mut limbs: GenericArray<u64, S> = GenericArray::default();
    limbs
        .as_mut_slice()
        .copy_from_slice(&r2.limbs[0..r2.limbs.len() / 2]);

    BigUInt { limbs }
}

fn reduce<S: ArrayLength + Add + Div<U2>>(
    val: &BigUInt<Double<S>>,
    m: &BigUInt<S>,
    np: u64,
) -> BigUInt<S>
where
    Double<S>: ArrayLength,
{
    let mut to_reduce = val.clone();
    let mut carry: bool = false;
    let len = to_reduce.limbs.len();
    for _ in 0..m.limbs.len() {
        if to_reduce.limbs[0] != 0 {
            let copies = np.wrapping_mul(to_reduce.limbs[0]);
            let factor = m.widening_mul(&copies.into());
            (to_reduce, carry) = to_reduce.carrying_add(&factor);
        }
        to_reduce = to_reduce.shift_right_one();
        if carry {
            to_reduce.limbs[len - 1] = 1;
        }
        carry = false;
    }
    let mw = m.widen();
    if to_reduce.gte(&mw) {
        to_reduce = to_reduce.wrapping_subtract(&mw)
    }
    BigUInt::truncate_from(&to_reduce)
}

#[cfg(test)]
mod tests {
    use std::ops::{Add, Div};

    use generic_array::sequence::GenericSequence;
    use generic_array::typenum::{U1, U2, U4, U6, U8, U16, U32, U64, Unsigned};
    use generic_array::{ArrayLength, GenericArray, arr};

    use super::mod_exp;
    use crate::bigint::{BigUInt, Double};

    #[test]
    fn uint_from_u64_puts_value_in_low_limb() {
        let base: BigUInt<U2> = BigUInt::from(3);
        let exp: BigUInt<U2> = BigUInt::from(11);
        let div: BigUInt<U2> = BigUInt::from(15);
        let result = mod_exp(&base, &exp, &div);
        assert_eq!(result.limbs, arr![12, 0]);
    }

    // ======== mod_exp ========
    // Contract under test: for an odd modulus m > 1 and base < m,
    // mod_exp(base, exp, m) = base^exp mod m, fully reduced.

    const MAX: u64 = u64::MAX;

    fn pow_mod<S: ArrayLength + Add + Div<U2>>(
        base: &GenericArray<u64, S>,
        exp: &GenericArray<u64, S>,
        m: &GenericArray<u64, S>,
    ) -> GenericArray<u64, S>
    where
        Double<S>: ArrayLength,
    {
        let big = |limbs: &GenericArray<u64, S>| BigUInt {
            limbs: limbs.clone(),
        };
        mod_exp(&big(base), &big(exp), &big(m)).limbs
    }

    /// The single-limb value `v`, zero-extended to S limbs.
    fn small<S: ArrayLength>(v: u64) -> GenericArray<u64, S> {
        let mut limbs = GenericArray::<u64, S>::default();
        limbs[0] = v;
        limbs
    }

    /// Big-endian hex, zero-extended to S limbs.
    fn hex<S: ArrayLength>(digits: &str) -> GenericArray<u64, S> {
        let mut limbs = GenericArray::<u64, S>::default();
        assert!(digits.len() <= 16 * limbs.len(), "value too wide");
        for (i, chunk) in digits.as_bytes().rchunks(16).enumerate() {
            let chunk = std::str::from_utf8(chunk).unwrap();
            limbs[i] = u64::from_str_radix(chunk, 16).unwrap();
        }
        limbs
    }

    // ---- independent reference ----

    fn less_than(a: &[u64], b: &[u64]) -> bool {
        a.iter().rev().lt(b.iter().rev())
    }

    /// acc = acc + b mod m, for acc, b < m.
    fn add_mod(acc: &mut [u64], b: &[u64], m: &[u64]) {
        let mut carry = false;
        for (x, &y) in acc.iter_mut().zip(b) {
            (*x, carry) = x.carrying_add(y, carry);
        }
        if carry || !less_than(acc, m) {
            let mut borrow = false;
            for (x, &y) in acc.iter_mut().zip(m) {
                (*x, borrow) = x.borrowing_sub(y, borrow);
            }
        }
    }

    fn bit(value: &[u64], i: usize) -> bool {
        (value[i / 64] >> (i % 64)) & 1 == 1
    }

    /// a * b mod m by double-and-add.
    fn mul_mod<S: ArrayLength>(
        a: &GenericArray<u64, S>,
        b: &GenericArray<u64, S>,
        m: &GenericArray<u64, S>,
    ) -> GenericArray<u64, S> {
        let mut acc = GenericArray::<u64, S>::default();
        for i in (0..64 * b.len()).rev() {
            let doubled = acc.clone();
            add_mod(&mut acc, &doubled, m);
            if bit(b, i) {
                add_mod(&mut acc, a, m);
            }
        }
        acc
    }

    /// base^exp mod m by square-and-multiply, skipping leading zero bits.
    fn reference<S: ArrayLength>(
        base: &GenericArray<u64, S>,
        exp: &GenericArray<u64, S>,
        m: &GenericArray<u64, S>,
    ) -> GenericArray<u64, S> {
        assert!(less_than(base, m), "test input must satisfy base < m");
        let mut acc = small::<S>(1);
        for i in (0..64 * exp.len()).rev().skip_while(|&i| !bit(exp, i)) {
            acc = mul_mod(&acc, &acc, m);
            if bit(exp, i) {
                acc = mul_mod(&acc, base, m);
            }
        }
        acc
    }

    fn check<S: ArrayLength + Add + Div<U2>>(
        base: &GenericArray<u64, S>,
        exp: &GenericArray<u64, S>,
        m: &GenericArray<u64, S>,
    ) where
        Double<S>: ArrayLength,
    {
        assert_eq!(
            pow_mod(base, exp, m),
            reference(base, exp, m),
            "base = {base:x?}, exp = {exp:x?}, m = {m:x?}"
        );
    }

    /// Deterministic pseudorandom limbs (splitmix64).
    struct Rng(u64);

    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            z ^ (z >> 31)
        }

        fn limbs<S: ArrayLength>(&mut self) -> GenericArray<u64, S> {
            GenericArray::generate(|_| self.next())
        }

        /// A value below m, where the top limb of m is non-zero.
        fn below<S: ArrayLength>(&mut self, m: &GenericArray<u64, S>) -> GenericArray<u64, S> {
            let mut val = self.limbs::<S>();
            let top = val.len() - 1;
            val[top] %= m[top];
            val
        }
    }

    // ---- single limb: checked against native u128 arithmetic ----

    fn pow_u64(base: u64, mut exp: u64, m: u64) -> u64 {
        let (mut acc, mut base, m) = (1u128, base as u128, m as u128);
        while exp > 0 {
            if exp & 1 == 1 {
                acc = acc * base % m;
            }
            base = base * base % m;
            exp >>= 1;
        }
        acc as u64
    }

    #[test]
    fn single_limb_matches_u128() {
        let moduli = [
            3,
            5,
            15,
            97,
            0xffff_fffb,
            (1 << 61) - 1,
            (1 << 63) - 25,
            (1 << 63) + 1,
            MAX - 58,
            MAX,
        ];
        for m in moduli {
            for base in [0, 1, 2, m / 2, m - 2, m - 1] {
                for exp in [0, 1, 2, 3, 64, 65537, 1 << 63, MAX] {
                    assert_eq!(
                        pow_mod::<U1>(&arr![base], &arr![exp], &arr![m]),
                        arr![pow_u64(base, exp, m)],
                        "base = {base:#x}, exp = {exp:#x}, m = {m:#x}"
                    );
                }
            }
        }
    }

    // ---- identities ----

    #[test]
    fn trivial_exponents_and_bases_all_sizes() {
        fn run<S: ArrayLength + Add + Div<U2>>()
        where
            Double<S>: ArrayLength,
        {
            let mut rng = Rng(1);
            let mut m = rng.limbs::<S>();
            m[0] |= 1;
            m[S::USIZE - 1] |= 1 << 63;
            let base = rng.below(&m);
            let zero = small::<S>(0);
            let one = small::<S>(1);
            // m is odd, so lowering its low limb cannot borrow
            let mut minus_one = m.clone();
            minus_one[0] -= 1;

            assert_eq!(pow_mod(&base, &zero, &m), one, "a^0");
            assert_eq!(pow_mod(&zero, &zero, &m), one, "0^0");
            assert_eq!(pow_mod(&base, &one, &m), base, "a^1");
            assert_eq!(pow_mod(&zero, &base, &m), zero, "0^e");
            assert_eq!(pow_mod(&one, &base, &m), one, "1^e");
            assert_eq!(pow_mod(&minus_one, &small(2), &m), one, "(-1)^2");
            assert_eq!(pow_mod(&minus_one, &small(3), &m), minus_one, "(-1)^3");
        }
        run::<U1>();
        run::<U2>();
        run::<U4>();
        run::<U8>();
        run::<U16>();
    }

    #[test]
    fn small_modulus_in_wide_type() {
        for m in [3u64, 15, 97, 65537] {
            for base in [0, 1, 2, m - 1] {
                for exp in [0, 1, 2, 11, MAX] {
                    let expected = pow_u64(base, exp, m);
                    let (b, e) = (small::<U4>(base), small::<U4>(exp));
                    assert_eq!(
                        pow_mod(&b, &e, &small(m)),
                        small(expected),
                        "{base}^{exp} mod {m}"
                    );
                }
            }
        }
    }

    #[test]
    fn exponent_wider_than_one_limb() {
        // 2^127 - 1 is prime, so 3^(p - 1) = 1 and 3^p = 3
        let p = arr![MAX, MAX >> 1];
        let mut p_minus_one = p.clone();
        p_minus_one[0] -= 1;
        assert_eq!(pow_mod::<U2>(&small(3), &p_minus_one, &p), small(1));
        assert_eq!(pow_mod::<U2>(&small(3), &p, &p), small(3));

        // 2 has order 127, and 2^64 mod 127 = 2
        assert_eq!(pow_mod::<U2>(&small(2), &arr![0, 1], &p), small(4));
    }

    #[test]
    fn modulus_with_zero_low_limbs_above_one() {
        // m = 2^192 + 1
        let m = arr![1, 0, 0, 1];
        for base in [small(0), small(1), small(MAX), arr![0, 0, 0, 1]] {
            for exp in [small(2), small(5), arr![7, 1, 0, 0]] {
                check::<U4>(&base, &exp, &m);
            }
        }
    }

    // ---- pseudorandom inputs against the reference ----

    fn random_cases<S: ArrayLength + Add + Div<U2>>(seed: u64, rounds: usize)
    where
        Double<S>: ArrayLength,
    {
        let mut rng = Rng(seed);
        for _ in 0..rounds {
            let mut m = rng.limbs::<S>();
            m[0] |= 1;
            let top = m.len() - 1;

            // top bit set, top bit clear, very small top limb
            let mut high = m.clone();
            high[top] |= 1 << 63;
            let mut low = m.clone();
            low[top] = (low[top] >> 1) | (1 << 62);
            low[0] |= 1; // for one limb, the shift above moved the odd bit
            let mut short = m.clone();
            short[top] = 3;

            for m in [high, low, short] {
                let base = rng.below(&m);
                // one limb of exponent keeps the reference quick
                check(&base, &small(rng.next()), &m);
            }
        }
    }

    #[test]
    fn random_64_bit() {
        random_cases::<U1>(64, 100);
    }

    #[test]
    fn random_128_bit() {
        random_cases::<U2>(128, 40);
    }

    #[test]
    fn random_256_bit() {
        random_cases::<U4>(256, 20);
    }

    #[test]
    fn random_512_bit() {
        random_cases::<U8>(512, 6);
    }

    #[test]
    fn random_1024_bit() {
        random_cases::<U16>(1024, 2);
    }

    // ---- protocol properties ----

    fn diffie_hellman<S: ArrayLength + Add + Div<U2>>(seed: u64)
    where
        Double<S>: ArrayLength,
    {
        let mut rng = Rng(seed);
        let mut m = rng.limbs::<S>();
        m[0] |= 1;
        m[S::USIZE - 1] |= 1 << 63;
        let g = small::<S>(5);
        let (a, b) = (rng.limbs::<S>(), rng.limbs::<S>());
        let public_a = pow_mod(&g, &a, &m);
        let public_b = pow_mod(&g, &b, &m);
        assert_eq!(pow_mod(&public_a, &b, &m), pow_mod(&public_b, &a, &m));
    }

    #[test]
    fn diffie_hellman_shared_secrets_agree() {
        diffie_hellman::<U2>(21);
        diffie_hellman::<U4>(22);
        diffie_hellman::<U8>(23);
        diffie_hellman::<U16>(24);
    }

    #[test]
    fn rsa_512_round_trip() {
        let n = hex::<U8>(
            "dca39469379d57b57a2bff1c02fea21538583dd92db5a3b4c9830e54fa3b404181aa3774911ea497ce0d096fce3618f9a66f0c6988a832837ac528d223bd0853",
        );
        let d = hex(
            "262928b7160661b022a44f6841e0569a42f78822f2f3f28f8736e298b1fae37edea98f3d35832231a254fdbd13838edd3ef62edce26c9b1b16223595f416ddb1",
        );
        let e = small(65537);
        let message = hex(
            "43f4a21368c3bd1334f20ed5672d6a07cce0a9c419c613f4ae662377fb4a78ec63f5860972c98f30c5a65ab6270633fdc66b0726f8abf30f121ef9c02752d048",
        );
        let cipher = hex(
            "d564ee483ce6ed40b97c455b93b1fb043d281a2afcf1715f5270f5245ae7f16c7e20f958f5257c007a795dc6eea689953378be2034eaa246032f1e36741149be",
        );
        assert_eq!(pow_mod(&message, &e, &n), cipher, "encrypt");
        assert_eq!(pow_mod(&cipher, &d, &n), message, "decrypt");
    }

    #[test]
    fn rsa_1024_round_trip() {
        let n = hex::<U16>(
            "ea2476bd76002e138d3145ea4ac15d8f3afd7f89be76b07e59bf9652b340aed6cb9b041f66be0d1de60196e6b0b85743395497398c938c68ada81e82d24ca395991477cfdd02d62546b62652d9bb94ab42cd163f39ea9981ca2eac522f630f0966503d0e34254ca61995653f5328ef35d6bbd126ae3a33a613018c271b8ca457",
        );
        let d = hex(
            "f70020831dc872d30d4fbd81bbfae0c8086303f83b84da0b70823c0262370a3a6defca199639477d12f6fa49c283b50aa5a02727feb4689ac51765987c617cee7f45eaf05f7b1ccb30c86d36178804407d4fa59970061dfa6096c001d9288d898c2f49dde4159343eaa64a1f190e24179828ea24070f72dd9c2ad763ae2f501",
        );
        let e = small(65537);
        let message = hex(
            "e97115a3455369f8eef89006ba0db9f0ff3f95245b28dbc0470aab3608fcd1e3c306fc98b121749f1f6f3443e5e8e1a600f982d56dd3ad4a9327690edf5d74ea90afd2638cd449a354c55c02860ad6fa895e334ef3c1841fa1ce7b305a9d7b8797b56a2100143febb77a4aae0ef1da6a294bd4dd075b208d729da49bf663cd95",
        );
        let cipher = hex(
            "374d4c55557039a7b3520c0f63ebc0fda210ef7b2a41b6f03fdf821686855de6ff66f7869fff80198bd190fb7760cbcf358bc0aa1c6243e92029c2f246cbca12c846b30f86e8a40b507b2b154114830fc1cf781942a55c02cdb29e26e6a2c1548919677b8de8fb06bb20cd45d869f44cd5652fd35d122e0e15302bd382a92afa",
        );
        assert_eq!(pow_mod(&message, &e, &n), cipher, "encrypt");
        assert_eq!(pow_mod(&cipher, &d, &n), message, "decrypt");
    }

    // ---- known-answer vectors (computed with Python pow) ----

    #[test]
    fn known_answer_curve25519_p() {
        assert_eq!(
            pow_mod::<U4>(
                &hex("489e364788ba7b4e11e8ab2b422b956c6331c21617384c042e6f1931c1d4adab"),
                &hex("82dfe3fd359c8ab5ea44cae9d536640b6e0bcffb22af9bbbe20c38013bd29828"),
                &hex("7fffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffed")
            ),
            hex("6a918fc0e4d4ca31ad37273b35cfb3fb1e54cfe220f505c35406a971607d95be")
        );
    }

    #[test]
    fn known_answer_secp256k1_p() {
        assert_eq!(
            pow_mod::<U4>(
                &hex("792c7efef8b7ef0805b7a1af84aa7feccd0c5e41d2b8e471a4bd8a3a469622b6"),
                &hex("7aab40204dc43b3f84f8eacac0ffee7c5465840637aabbd9e4282d5c6bc7f64f"),
                &hex("fffffffffffffffffffffffffffffffffffffffffffffffffffffffefffffc2f")
            ),
            hex("c7aa82238a56587d46c73a0b0274f314395ab9e9f7f225ea3aa428d80a4a598c")
        );
    }

    #[test]
    fn known_answer_nist_p256_p() {
        assert_eq!(
            pow_mod::<U4>(
                &hex("817d112102f1b12dbfae53704e0db5637e781d48a6886fe3f186ebff88e55fd1"),
                &hex("18faf8088fe92b4b3aaf18dffdb7d92422d9482de45bdd141587c543f868be0e"),
                &hex("ffffffff00000001000000000000000000000000ffffffffffffffffffffffff")
            ),
            hex("a437fa904144f266bc441b70662506f1dc1979e1d6fd0a1e5586c4c549661e6a")
        );
    }

    #[test]
    fn known_answer_bls12_381_p() {
        assert_eq!(
            pow_mod::<U6>(
                &hex(
                    "5fd637d3d3114a51315acb070a34083ea31dfe1611f840d91dc0a0041be8618c9d907b77058d36c607b52e4ad0087f6"
                ),
                &hex(
                    "3cc00983f8a170f9323078e3fd4176e8e9c5d153a4004555b6f748639620094e2694fc729611a94bda792115f9296e67"
                ),
                &hex(
                    "1a0111ea397fe69a4b1ba7b6434bacd764774b84f38512bf6730d2a0f6b0f6241eabfffeb153ffffb9feffffffffaaab"
                )
            ),
            hex(
                "a35ec6a943c298b693b8a3c01f354a23a3c593ae2319439466b4e9a984fb4fe014b726879a5f877a78b794d3b1fdaff"
            )
        );
    }

    #[test]
    fn known_answer_512_bit() {
        assert_eq!(
            pow_mod::<U8>(
                &hex(
                    "47bd8a06224baf919067c32f18450a4c13f2e98498e9f9d8a6355f18e225c57a1c178115b77fd6ece6a459142911f9ccb15b395e238ee3af3784857b1b9dfd34"
                ),
                &hex(
                    "fd0861793799bf8c7e077403c10fa5bc2be1ce7b5fb6bbe243ddb9d2cbcd45ea2386bf0625f3a9ff165e6d87946a7c1c153905af3cae53d14b08bf13748e30d3"
                ),
                &hex(
                    "d02bc44497970b56e647372893e8d6beffb4fa3c657fd64cb4aac9c0252eb78027bbcb4f2047f8f578d34af8bd1a860c422446bc55086f13d181a7fc833d33c1"
                )
            ),
            hex(
                "b30b8d8170869ef3c72b4bdc2ea1cf14baa118dddd8c75f8b65817fc691785b2241105c1978755d70fc50c92fdd861273fba2f98b7f2792630c5af3bf6e900a6"
            )
        );
    }

    #[test]
    fn known_answer_1024_bit() {
        assert_eq!(
            pow_mod::<U16>(
                &hex(
                    "819f2ed3653becb0e862c9112f0e9becaa3a7e290adc51d3d2001007d1b352221fed1c3d2ef3a6358e10ae9da9b6471f8340982dd660c67e910e06d6cab15037efe26a1cd6b21891a0994e10baa6284b585038d91738d92707c44251b4af39c873fccbe8ed2e6cbdf3340120996b4b535fbd77685b8051ea8b10f12fd6ffb659"
                ),
                &hex(
                    "b266b225f8e21ea8c43ba649dfdf669bfcdcbc9353dbe4a642d63f7ec0be33c625e181a7a400063cd6cdfdcb091448bffa24776c5b6d936a40ba9000257b8783936292ec4e071756a4230ac69027a4a54ee93060d0c415d2cc6d110b4e924b188051395d13b1cb465c731a05a80f631ed5411522936b76199521b611ee75bcdc"
                ),
                &hex(
                    "fbc63e15ed8f33a47c3010be0e4227d21c458ea09913e2f70aa8c47bd71e52604dc265db602476438ac38ee1bbba12b254f256ff30ef3378fcb7388aa10f202c2ddd0e729d46237a8f2a3c2b6968f810043d9847a227f83539ba0c9f685fa776e6d6f1b56de1b30b123dbeb7936d46eba77e33a80ff8ace3f38108fd04392c25"
                )
            ),
            hex(
                "f87f1bf2a903f337443741f57a27ba96c14c91ddc0ea5eb5bb85b090b8d162cf80ec8a8cfc2999a8b73e0ad969e0c5cf97cdb92d7bc7cc123e24a7d09bf15dc6102fb6933166e8c3898d22be13fb28ba5235255f0fbf5f32961494660826c9ef31c21c214dccfc66f98d8baa7491ab51c3e9cc62866bdf05e5917a3c73216dd4"
            )
        );
    }

    #[test]
    fn known_answer_2048_bit() {
        assert_eq!(
            pow_mod::<U32>(
                &hex(
                    "82c3cc0863111e93709851b813f20119671b932f79ea3615bd984a4dddfb1a1bc7b638f6ab656c9846d0a666bedc78cb07c3035bc761eaad3a3212e92997345db63e05e08542212a89848ece861365c2ff42e6225bf470451aef51325c86d8c53bc054151948cffdf12777312de3de20796aa1c7d01736ce7a4b141ca0bc41ddfa935de0a819292d5afa4a29a5155bdd179913ac7c3da54b8891582b459e46efbf0f0f0427a6f4df4190ca759c9f1d475268e7e6874c879d80dd8df86a655a6558b9d32f8208cdfc8beedb763572fda7571ebabf949948e7d634344a4a7a44da94fe2b6992b06bc39d74b480abb0301cdc874419fd2ea1a6ab42f60aa70e9a59"
                ),
                &hex(
                    "f34bd55b55372481bb3cb1132d433f2dfaf31c01d97f98aacd6ee00f547e65493e0455bdbd2350a55e74529ddeba53fe8b1198bb788c6d0d63cd70b9699a341fd13b29d51c155dc0e4ccb88d26e573fc430b8d49f23bb5cc1f9502777c89aa674654c3cb6cebe884992c4f35bc69cadacbefa19953a70dbd9766003837d60a829f3c59d60743668ee10eec4107334f35915597a2513fa15449783af07d08e688cbe3c9ad4895292a26992e96c741a7f3e62cf0405cdd85119913ccd6421736feeaaaf7655858ca719988283b21f225ae369958947a8b579ffe3ee4402eda8710961228c273deecea82f652f0a3cea0795b8f72b9bf4fa2250ef37fac4c4bc871"
                ),
                &hex(
                    "ee2602a6e386210715c87aeadbd6ae0f90d997951ef74d3d465a92dfda7d32893426114764b51d73ebcdebeb45cb7736b70127883712b315b7d11d24d769aee4390351a2f52fc713b55569791fff80d29cbd785cd175b93e6dc34ef62e37ccd0bbf2c002edfc7562a836052edd44aae586910fa4df94560163f3f81835094121f7d86c0bfef34b55d68e9091d64feb33d523969a13255dc48df59c074297b22332352ee7493971da46453de7980643ce4aec28ede5b238f1053bc71433009e37a84593768a696b3c020a63eac769c68be726dcd5bd6358e81f0cb86e8b8de520438d3c9ee2d5ed75f9c59f4fc0f8f75cf7a03e23c5e9e037413fb1a15768b1e3"
                )
            ),
            hex(
                "8e65c93055ba9b0f9f0bc133b5e981588d5b9eb882727741d52b52107f3960b25032baa4e5b92113a84dca0a6bce1fed06829335f357b03217590709aa2dc9b2e25abd0d299023f6ec4d83d9c8f395d9de118a3d6dadd96ab1e3b3e2705a7310c1210cc9eb03c86a9d51d9817b9772e360ab929b21f7fd09ba0e625c67914deea752d653f8dcf6106ef7d4a0279edc5a123c486e2f7efc856adc86d77eec33535bb22f0b337e56ee2446f0f5af77fc247ca3467fceb0aacf8e64e3b2b04453e9fe4d68a577f58623bec9d5f077151c3836e249e7f3731c0191d4e8508b39389ed41c0108f4d450069c4dd263b9177d8f2e05208e7ab30dd371f77f68706a6d30"
            )
        );
    }

    #[test]
    fn known_answer_4096_bit_short_exponent() {
        assert_eq!(
            pow_mod::<U64>(
                &hex(
                    "5b1624a95428af0833e05a6189b3664e732cf2eb7c10d810d83189ce7cd3eb390b75771f0e13d42f87ca8e445ba2dbd80bded323c79a7bff9a06c1998007dcb81f89212dfbcd83f121170568879feda02f7e326af522aeea9d0ed15c71787a07e7be09fd286f479505ba5df50d60b1749fcc38966d045f8738819d7c836da0acbbf8141549580df12a1af0e8e4f2dfc0dfc859475c4fee679f2a25885b8032632abac6fe1e19d9956189896c2a4cd3ac78d0496e81053eef2ee6dcf4bc255b3f3299088dbf30532eb76305631cc0f4039fdafc89ff8a34518d15849e88ebea910b4309369f307e91d3326d87b49be452f9335b0b4bfe741ae23aac9c5714a1bdfd406d472f78ea457e4fc66a687bcf7c2f647e343c40f8b91f063f18f96e3b018ae27845facb1c5d7e4f483769a0edeab4ae2cec5899b72525f310ac64a74e11ce313587d068b7ce4ffa3cb4bd884e5cea7afa1a1264e75805a715190800741a53564519c70ccebfe7ec4778bde779b3580229f1bc0b8779f7b7b2829683aa5fbcd53670ef6bdbc9ce5eff64d7ebdb6fb9f5066244e15f443a87b4d2744c58c73c15731e4e687d2ded1f882cffb92324ed199102f9a4bda5d731f50d6989057c87901b9c516f1e9fe685331a23f0b9674c16e27b72637da0753ace8001a94f9f83a80c2647bec94b088d94e16602259f8f85656ae1ab95963d4645f3a4bf5862"
                ),
                &hex("10001"),
                &hex(
                    "e74e82e407bc83fea1779b1085f8c93d52c0cb158ec6852f7555296b7963fe8305f014c8a15564aac996cdfee0c82450400b8f79cc5ce57dfb4f6deda224f6b7a2fb9c6e290385a46d576e391b026a41d007f9423340d3f9350d38d30216b9b51a859ae127f20b71cdd2ab1d3af41d11e3bcfe95755dc6452b96e1b5a9ef12152d4212ed9f369acc1f349aa3b0948fd3821c7c5476757d0bfd7430368a4a89d36667f008234e869a7951a6ed17eeeeb336d63f3f19013ba7b564b45f764295824813434b5f504313331c9d6b316b1514be77742a2ecef40103df5d7fab4508cec484b6deb6760ee3905a29934ab3a0785de811b88b88c6ae7e162f57500a7946b3411916ad9d2fff9f6bf4dd464431303bc3a358ee440ebb20eea2c04bff142387d0d176741b56737b790e8ca58de7400a8bcdbd94533a2d65667a7b9ea3bba7c70a484c7936d0f1e8679de8857d5e893ef30f203cf74a7d0f561b4617f7b1b18119f061ef5b7e94aededc43511aa7aa40886acee0325786b997f9521e833c745bb9184336fd7c71fc6e630f9d2a66fa288eee9eb01271716995a1f5649954b40643d96d0e6b87652c9fb39e40aa1e33cf9196d44310376a4f7848d4db3af137b91515985c44d7c1593c02674d0fa5cfb5a1801c76f45951e92919c9a3f72f71c26b97d32ed53b8313e1b9a7ac7908b1d1d0f63ff61b64ba4a846d3e09c617bd"
                )
            ),
            hex(
                "1bdce956cb678ea4982b80008864c25cf47de22a45e40b497332d37776bbe898921f8dac93676d1804692559a3fdc06976c88de9b18c7561a90f01f57744dcd53fb402479820adb12555d4a07026d721932fd9b0fca23d4e2134cdb90805eef03a5d013b340da6135b93d2c1c18f7ba4949f94b8e17edfac99cf8caecc21056d9b40643d30d3c9eb9895d3bfce329f627179222782c55b1db84e360f56b2f1648e206cbd15512963cd9a4e82442e0cce38d9df2e2586aee026b8e2aeb941d337db844d392baf08553fc7093a45ef26f4df94d2017f1b68491c688557be46d2a6761ef5b5a5104836ec28a6b4d2784c628c9eddd8da1718271933fef93346967d6c699e4e4ff25ff793f022845d742101eca2fbb89fbf00f6b0fb3d052d45b82d502f25ef442695e36cde84b5386013ec88e170c5d05fe10b8fea783e9f22ccabd4428fb9d71a609bb7c09c554fe3d0fdee16260c183900fb8e7dcdea0e187afca80306381a1b11df3a3b9f08ca4c2c85873d0e4351c0cb0e9b9b6c2440729c0752f110bafa4262996f1a42a3ad66199509ef5cf35028e24f2af058e12a66218e466449a97ef9543368fab16bf6096ca7bff0b27c08998199ebf4256a6f784b8c1545558ac02f692fc90a587ac3d1acb6e7d3e4c7377370c834fae9b519eb0cb03feb41698ad37bc44e63f8cf8796cd6960232483f8f070070af43cb8abf3aa0f"
            )
        );
    }
}
