use std::ops::{Add, Div, Sub};

use crypto_bigint::bigint::{BigUInt, Double, Half};
use crypto_bigint::exp::mod_exp;
use crypto_bigint::primes::generate_prime;
use crypto_hash::sha256::Sha256;
use generic_array::ArrayLength;
use generic_array::typenum::U2;

use crate::pad::{self, decode, pad};

struct Key<S: ArrayLength> {
    pub(crate) modulus: BigUInt<S>,
    pub(crate) e: u64,
    pub(crate) sec_exp: BigUInt<S>,
}

impl<S: ArrayLength + Add + Div<U2>> Key<S>
where
    Double<S>: ArrayLength,
{
    fn encrypt(&self, msg: &[u8]) -> Option<Box<[u8]>> {
        let padded = pad(msg, None, &Sha256 {})?;

        Some(mod_exp(&padded, &self.e.into(), &self.modulus).to_be_bytes())
    }
    fn decrypt(&self, msg: &[u8]) -> Option<Box<[u8]>> {
        let padded = mod_exp(&BigUInt::from_be_bytes(msg)?, &self.sec_exp, &self.modulus);
        decode(padded, None, &Sha256 {})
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
    use generic_array::typenum::{U8, U32};

    use super::*;

    // Private key and ciphertexts from Project Wycheproof,
    // testvectors_v1/rsa_oaep_2048_sha256_mgf1sha256_test.json. Only vectors with an empty
    // label are used, since `decrypt` takes no label.
    const MODULUS: &str = "a2b451a07d0aa5f96e455671513550514a8a5b462ebef717094fa1fee82224e6\
        37f9746d3f7cafd31878d80325b6ef5a1700f65903b469429e89d6eac8845097\
        b5ab393189db92512ed8a7711a1253facd20f79c15e8247f3d3e42e46e48c98e\
        254a2fe9765313a03eff8f17e1a029397a1fa26a8dce26f490ed81299615d981\
        4c22da610428e09c7d9658594266f5c021d0fceca08d945a12be82de4d1ece6b\
        4c03145b5d3495d4ed5411eb878daf05fd7afc3e09ada0f1126422f590975a19\
        69816f48698bcbba1b4d9cae79d460d8f9f85e7975005d9bc22c4e5ac0f7c1a4\
        5d12569a62807d3b9a02e5a530e773066f453d1f5b4c2e9cf7820283f742b9d5";
    const PRIVATE_EXPONENT: &str = "24cdc62317f5d72a6f6ba6cc9632899b01d1ff28867d72f61688995bc855a4e4\
        20a8405250089bdb13cf8e09543827b748b9d27fbb2b4d9e20af8c5a6a862796\
        d1a4cc18ad16ea678bc1bd4a83bbbe9c5e57453b5ce7388e41a3ba4ce2b77b44\
        38a229e954f720dae0353dc088ac8a76b26dc276f8e1b7851ddd6398ad16ff2e\
        78195123b9b036e945c38c9d12434f6df76fe22359eb3e1ac9c011678fc926fa\
        d3ae475a4fffff55feb2d147e9c894f4c0e29a599e762462482d968bf4278094\
        5fc0d2c31c573c4431b8f4fe8b8c67bec815abd44f7a86edca1c2308737358d2\
        c2ae5e2e0e2dadf730980262377e58b13b7d9992060a0bc870ccfdb4a9319ee1";
    const MESSAGE_TC1: &str = "";
    const CIPHERTEXT_TC1: &str = "6e62bf24d95aff6868afec2a92a445b6458f16f688c19fe1212f66a631378316\
        53cedd359d8cff4dd485d77dfd55812c181373201f54aafd65730d2a304e6234\
        55d51125d891e65d97fce52341cae45fb64c38a384a1c621e2713ee6794633f0\
        29a9fd4d774f56551eac2176162e162640f25eab873a3451c475570f19228bce\
        de4c67c370a75ed7fabccd538c9819eff182481b10d42f1a9f6a05373b8cf9b7\
        1818d467bd3b8ebacb619e8ad42916e600c043effceb3855bc48a629e60ae886\
        f51b2a7876b0e623fb2ce68af4b039242f963adb0e4240aed0ed07f65f1ee7c0\
        cc77d210d0c2d1dc10c81b881aa0c9c9e9499665cf2970d2ccfeeb3191531765";
    const MESSAGE_TC2: &str = "0000000000000000000000000000000000000000";
    const CIPHERTEXT_TC2: &str = "207180c340658b5154ae45d2e4e7326a0997c683a26b595e536a29333c4b6614\
        9af85e029d5419a39e3a147b221516ffd86b6b4b66c3e0c4c49fe8c57a2f5c37\
        b8704b9b592b80db9cd788a4ed51ab4f0a1cbed63bd18d1f06a22f225866b0c2\
        c417cb23473b7ba4250b1353bd2e5b4f0f937cd2efe5fa38db3c295f7748b970\
        088657db4aa9a76e1ee6fbff166ec1861d00d085326c7384bdd1bc2f400d4f74\
        dbdfadaf3fdc46073e668573e02030b9eb5af58eb540c66677a771194479ec00\
        98d858a2ea45d0ba1e6b32440dfbac745000554d51a17684ca964b02a74d479f\
        1d432ef763ef4059715a4348cfe36a215359712f25b6977903be4adb92febbf6";
    const MESSAGE_TC7: &str = "e0e1e2e3e4e5e6e7e8e9eaebecedeeeff0f1f2f3f4f5f6f7f8f9fafbfcfdfeff";
    const CIPHERTEXT_TC7: &str = "096958786ee7972050d67a9e4b69d6c6af7db7cc674386df725770dd29129b82\
        6e39552330104c8d71e6cc3a3014dd2f61b54153af51b0438d447ee939f9e3c1\
        3bb8b00a37dea6a068f6c9d27e848b1be7a1eeeb3ee50b78036fba95ae46948c\
        a5b13f356ea24db10f60dc09e4b8bad8f766b668ef72524432080a0ce00ed676\
        d6d5e354984b1078520412525848156d06f0652469f95791baa3d9a798ae5370\
        94f76f976faecd5c9ce0c930a75910c63dacf63485cb4b5e7bdbcf4d80e74037\
        eaa1a8fe4b52930bec6be99cf6ac88cf5878dbf6859d456a95dbc34654eec425\
        de84ca2a535d517403a9aada827e7d0093ecfc97ed056a7652825e9a45cb2dcb";
    const MESSAGE_TC11: &str = "7878787878787878787878787878787878787878787878787878787878787878\
        7878787878787878787878787878787878787878787878787878787878787878\
        7878787878787878787878787878787878787878787878787878787878787878\
        7878787878787878787878787878787878787878787878787878787878787878\
        7878787878787878787878787878787878787878787878787878787878787878\
        787878787878787878787878787878787878787878787878787878787878";
    const CIPHERTEXT_TC11: &str = "7efb69f1137d6a6e813b7ab75bf0400b3d07a442b88ab048675dc06b0215fc1a\
        2e033263ec31a6c1d2eac56cb0470d69022a48131d1f000bbed70586b80cf635\
        6465c8834daced7ea2a5ff8ef9c44d5ab828ffbf0556a6394752a4a28a70cae2\
        0084e1236f042f6c29de5cb34ef73acba5abcc7ccb3a26342701df3b9daa945d\
        9fa5bf0b9b10306655e56370183f50fb8321f8f0cd1c72114791fca5df216629\
        6b509b01a0b291c46110787cebe69d41b3b1e89590bc2f5e5d49ea24ae0f1207\
        eef1aee54b9760553e80c5506a8a8a75732e92875025f0bfd5ead71e4340c8a9\
        fa16dcd5a7dc96d8c4a7dc4e91f47a69366445c4695c8bad578ffe52bb672f65";

    fn decode_hex(hex: &str) -> Vec<u8> {
        (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
            .collect()
    }

    fn wycheproof_key() -> Key<U32> {
        Key {
            modulus: BigUInt::from_be_bytes(&decode_hex(MODULUS)).unwrap(),
            e: 65537,
            sec_exp: BigUInt::from_be_bytes(&decode_hex(PRIVATE_EXPONENT)).unwrap(),
        }
    }

    fn check_decrypt(ciphertext: &str, message: &str) {
        let decrypted = wycheproof_key().decrypt(&decode_hex(ciphertext));
        assert_eq!(decrypted.as_deref(), Some(decode_hex(message).as_slice()));
    }

    #[test]
    fn test_multiplicative_inverse() {
        let result = multiplicative_inverse(11, 26).unwrap();
        assert_eq!(result, 19);
    }

    #[test]
    fn test_decrypt_wycheproof_tc1() {
        check_decrypt(CIPHERTEXT_TC1, MESSAGE_TC1);
    }

    #[test]
    fn test_decrypt_wycheproof_tc2() {
        check_decrypt(CIPHERTEXT_TC2, MESSAGE_TC2);
    }

    #[test]
    fn test_decrypt_wycheproof_tc7() {
        check_decrypt(CIPHERTEXT_TC7, MESSAGE_TC7);
    }

    #[test]
    fn test_decrypt_wycheproof_tc11() {
        check_decrypt(CIPHERTEXT_TC11, MESSAGE_TC11);
    }

    #[test]
    fn test_encrypt_round_trip() {
        // A 1024-bit key, which holds messages of up to 62 bytes.
        let key = generate_key::<U8>();
        for len in [0, 1, 32, 62] {
            let message: Vec<u8> = (0..len).map(|i| i as u8).collect();
            let ciphertext = key.encrypt(&message).expect("message fits");
            assert_eq!(ciphertext.len(), 128);
            let decrypted = key.decrypt(&ciphertext);
            assert_eq!(
                decrypted.as_deref(),
                Some(message.as_slice()),
                "message length {len}"
            );
        }
    }

    #[test]
    fn test_encrypt_is_randomized() {
        let key = wycheproof_key();
        let first = key.encrypt(b"message").unwrap();
        let second = key.encrypt(b"message").unwrap();
        assert_ne!(first, second);
    }

    #[test]
    fn test_encrypt_rejects_long_message() {
        // 190 bytes is the longest message for a 2048-bit key.
        assert!(wycheproof_key().encrypt(&[0; 191]).is_none());
    }

    #[test]
    fn test_decrypt_rejects_wrong_length() {
        let key = wycheproof_key();
        for len in [0, 255, 257] {
            assert!(key.decrypt(&vec![0; len]).is_none(), "length {len}");
        }
    }

    #[test]
    fn test_decrypt_rejects_tampered_ciphertext() {
        let mut ciphertext = decode_hex(CIPHERTEXT_TC7);
        ciphertext[255] ^= 1;
        assert!(wycheproof_key().decrypt(&ciphertext).is_none());
    }
}
