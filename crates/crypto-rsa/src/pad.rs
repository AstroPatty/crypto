use crypto_bigint::bigint::BigUInt;
use crypto_hash::hash::HashFunction;
use crypto_hash::mgf::mgf1;
use generic_array::{ArrayLength, GenericArray};
use rand::{Rng, RngExt};

pub fn pad<S: ArrayLength>(
    message: &[u8],
    label: Option<&[u8]>,
    hash_function: &impl HashFunction,
) -> Option<BigUInt<S>> {
    let k = S::to_usize() * 8; // for these libraries, ArraySize always refers to the number of u64s
    // in an BigUInt/BigInt.
    let hlen = hash_function.output_byte_size() as usize;
    let mlen = message.len();
    if mlen > (k - 2 * hlen - 2) {
        return None;
    }
    let padding: Vec<u8> = vec![0; k - 2 * hlen - 2 - mlen];

    let mut db: Vec<u8> = hash_function.hash(&label.unwrap_or(&[])).into();
    db.extend(padding);
    db.extend([0x01]);
    db.extend(message);

    let mut rng = rand::rng();
    let seed: Vec<u8> = (0..hlen).map(|_| rng.random()).collect();
    let dbmask = mgf1(&seed, (k - hlen - 1) as u64, hash_function)?;
    let masked_db: Vec<u8> = (0..k - hlen - 1)
        .map(|i| db.get(i).unwrap() ^ dbmask[i])
        .collect();

    let seed_mask = mgf1(&masked_db, hlen as u64, hash_function)?;
    let mut encoded: Vec<u8> = vec![0x00];
    encoded.extend((0..hlen).map(|i| seed[i] ^ seed_mask[i]));
    encoded.extend(masked_db);

    BigUInt::from_be_bytes(&encoded.as_slice())
}

pub fn decode<S: ArrayLength>(
    msg: BigUInt<S>,
    label: Option<&[u8]>,
    hash_function: &impl HashFunction,
) -> Option<Box<[u8]>> {
    let k = S::to_usize() * 8; // for these libraries, ArraySize always refers to the number of u64s
    let lhash: Vec<u8> = hash_function.hash(&label.unwrap_or(&[])).into();
    let bytes = msg.to_be_bytes();
    let hlen = hash_function.output_byte_size() as usize;
    if bytes[0] != 0x00 {
        return None;
    }
    let masked_seed: Box<[u8]> = Box::from(&bytes[1..1 + hlen]);
    let masked_db: Box<[u8]> = Box::from(&bytes[1 + hlen..]);

    let seed_mask = mgf1(&masked_db, hlen as u64, hash_function)?;
    let seed: Box<[u8]> = (0..seed_mask.len())
        .map(|i| seed_mask[i] ^ masked_seed[i])
        .collect();

    let db_mask = mgf1(&seed, (k - hlen - 1) as u64, hash_function)?;
    let db: Box<[u8]> = (0..db_mask.len())
        .map(|i| db_mask[i] ^ masked_db[i])
        .collect();
    if db[0..lhash.len()] != lhash {
        return None;
    }
    let mut msg_start = 0;
    for i in lhash.len()..db.len() {
        if db[i] == 0x00 {
            continue;
        } else if db[i] == 0x01 {
            msg_start = i + 1;
            break;
        }
        return None;
    }
    if msg_start == 0 {
        return None;
    }
    if msg_start == db.len() {
        return Some(Box::from([]));
    }
    return Some(Box::from(&db[msg_start..]));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crypto_hash::sha256::Sha256;
    use generic_array::typenum::{U16, U32, U64};

    // Known-answer vectors from Project Wycheproof,
    // testvectors_v1/rsa_oaep_2048_sha256_mgf1sha256_test.json. Wycheproof publishes
    // ciphertexts, so each `encoded` value is that ciphertext decrypted with the file's
    // private key, and `seed` is the seed recovered from it.
    //
    // `pad` chooses a random seed, so its output is unmasked and then re-masked with the
    // vector's seed, which must reproduce the vector's encoded message exactly.

    const K: usize = 256; // 2048-bit modulus
    const HLEN: usize = 32;

    struct Vector {
        message: &'static str,
        label: &'static str,
        seed: &'static str,
        encoded: &'static str,
    }

    fn decode_hex(hex: &str) -> Vec<u8> {
        (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
            .collect()
    }

    fn xor_with_mask(data: &[u8], mask_seed: &[u8]) -> Vec<u8> {
        let mask = mgf1(mask_seed, data.len() as u64, &Sha256).unwrap();
        data.iter().zip(mask.iter()).map(|(a, b)| a ^ b).collect()
    }

    /// Converts the padded integer to its K-byte big-endian form. Limbs are ordered from
    /// least to most significant.
    fn to_bytes(value: &BigUInt<U32>) -> Vec<u8> {
        value
            .limbs
            .iter()
            .rev()
            .flat_map(|limb| limb.to_be_bytes())
            .collect()
    }

    /// Splits an encoded message into its seed and data block.
    fn unmask(encoded: &[u8]) -> (Vec<u8>, Vec<u8>) {
        let (masked_seed, masked_db) = encoded[1..].split_at(HLEN);
        let seed = xor_with_mask(masked_seed, masked_db);
        let db = xor_with_mask(masked_db, &seed);
        (seed, db)
    }

    /// Builds an encoded message from a seed and data block.
    fn mask(seed: &[u8], db: &[u8]) -> Vec<u8> {
        let masked_db = xor_with_mask(db, seed);
        let masked_seed = xor_with_mask(seed, &masked_db);
        [vec![0x00], masked_seed, masked_db].concat()
    }

    fn check_vector(vector: Vector) {
        let message = decode_hex(vector.message);
        let label = decode_hex(vector.label);
        let expected_seed = decode_hex(vector.seed);
        let expected = decode_hex(vector.encoded);

        // Check the helpers against the vector before relying on them.
        let (seed, expected_db) = unmask(&expected);
        assert_eq!(seed, expected_seed);

        let known = BigUInt::<U32>::from_be_bytes(&expected).expect("256 bytes");
        let decoded = decode(known, Some(&label), &Sha256);
        assert_eq!(decoded.as_deref(), Some(message.as_slice()));

        // An empty label in the vectors is exercised as both `None` and `Some(&[])`.
        let mut labels = vec![Some(label.as_slice())];
        if label.is_empty() {
            labels.push(None);
        }

        for label in labels {
            let padded = pad::<U32>(&message, label, &Sha256).expect("message fits");
            let encoded = to_bytes(&padded);
            assert_eq!(encoded.len(), K);
            assert_eq!(encoded[0], 0x00);

            let (_, db) = unmask(&encoded);
            assert_eq!(db, expected_db);
            assert_eq!(mask(&expected_seed, &db), expected);
        }
    }

    #[test]
    fn wycheproof_tc1() {
        check_vector(Vector {
            message: "",
            label: "",
            seed: "0cd093f602b702dab3162f1853fb22978f2af910e27edb53ad3e88db7ed99961",
            encoded: "00c93e17e4b297dbb0ab2061fe029b76027770ccb1edf190ece248f63f7d55f7\
                23ce0d3c3d546b3dfc358411254320649d31f2b6f72ee39b9d5a36ca07e801a4\
                a455d97ce63e23aa0a4ee868863141851bf010bedc848c8fd8b74b1074d1a6c1\
                ecafa4b102bd68263d17f94279c032f35e3c7862e9b4c591c147205a53e237cc\
                afc94350d59918f15be2708b9622bfee247387fccd107ddde6261e7a68c3f44d\
                3c1fac490823c4f525942f9f5b989cbeb9e27ed47fdc989ab980cae8d85638c9\
                6ba3a6c584ab99682578898d0bce843cac6cb1b6e6a0094ae1e88a41b67d1e90\
                79f9cf46e8477be8d5bce57f8449ad28bb72e638cb706ba5ccba248888cbf208",
        });
    }

    #[test]
    fn wycheproof_tc2() {
        check_vector(Vector {
            message: "0000000000000000000000000000000000000000",
            label: "",
            seed: "3c233c5f75a9e025937ca17c5cffc4f237e814ac374240261e0c5eec711118fe",
            encoded: "007fdc7920e2e8283a31fd252277d47d10412a266c2e7fadf9333865b4b07837\
                cd95b4968f860a6b1c467696bf170a0f95cf4a16bfbe20671d22a370cfe20e2f\
                3ba305c4c2656cb88d5b877a59e21a02ad68ac3ef2b39481c4d02763bc8437c2\
                956e0ad91f10d0594c069772cfcfe502bb9b9fdeb04cf5fda7366c7f6110e7b0\
                3e3525ed1938e748b969c77a88aabd1c3957f0b8768971cc6de8ffec72e9abab\
                fb3dd381399905fe7c854318257eb1cd932f09eecbe3023047861bcf79b30faa\
                31bb355c719a06e38c61c3df54cc248a01814dfc0e532b3b7621b2eb21734067\
                db649297e69f7c18962ecee078951ed048ec4a9e40b11724694ad43bbba09553",
        });
    }

    #[test]
    fn wycheproof_tc7() {
        check_vector(Vector {
            message: "e0e1e2e3e4e5e6e7e8e9eaebecedeeeff0f1f2f3f4f5f6f7f8f9fafbfcfdfeff",
            label: "",
            seed: "008b60932098817998f3d6f3e7c7806706138deb50ef1e44faeb629114a4daf7",
            encoded: "004d7ecf6cfd331a8268453903bf6f43d2668f150132291f26f97c5558d286c9\
                2b2500e3d9251d2dd5b8abe4a134982573559814bce66df367b4050b0afd7b84\
                dcfddb21671c4a50479ebfc1d9dc414e2b1027a2006721a9fd9d39fbee3d9b67\
                5f3062cad304ab6f9bab59041f6ac2a094734c3cbdc1919352ceeaf03179d5db\
                f0c23a8d7f0b7988a2898ba2b9b059a5c5759d874fe3a2bfae93b62d06a00f93\
                eb836ecd2d992ffabd160ac24cb8cb555096bd3c70466b11a77db5efaedbc92f\
                d4ceb68f777d1c431b967e913ea15ec8f5aec24bd5f560cbb2766980ba50974b\
                103504590470a5675dc9343f8cd713ed7a3fe31366f6567c6907739da5b9bd42",
        });
    }

    #[test]
    fn wycheproof_tc8() {
        check_vector(Vector {
            message: "313233343030",
            label: "0000000000000000",
            seed: "4bfcf300b8341a2173d3046372a943e2c4046945f48502d6a6730eab40c8fc82",
            encoded: "00998aa44a0a24a7286b8452d3dcaed9b78ff3b903c0a6afd346e3b1120a258f\
                ed94d09f6c45b3421fb55f4a86ca4ec0a63f031dbbb41dc5ab8d23107f8b7c98\
                3f7cd54e38af7ccc3106549c03d9c38de27ee535e007618d61b0931c0abdd778\
                2606a055f9ceacb46736078c8dab4f8799851a5c3160f7e6e0ff2ab3f8b1e64c\
                96c0c8bcbe9cb9978745358666facba7e98994f068ca0ce9088168965593ee38\
                0784d79cd810425a2969661f6327ba6f342f6814c4b06024f44c71ec5bed5d00\
                33ec4982f2ef5e26d9760088b1b9a364f1a83b92505186471f3550a0268ed31b\
                45a41774f9f93b58cafad00d60a8333980a46b4fda951ac3996c6df956246c14",
        });
    }

    #[test]
    fn wycheproof_tc10() {
        check_vector(Vector {
            message: "313233343030",
            label: "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
            seed: "4bfcf300b8341a2173d3046372a943e2c4046945f48502d6a6730eab40c8fc82",
            encoded: "00f4037a8d72e7c130c24cee5f1ac3b960d8ff9cb6ab1dc5e5160ed4def00afb\
                ef588822b082f67a03d3c1b185b6f6fde6c6e4a7657dc96a2ec3509aaa7043b5\
                1e7cd54e38af7ccc3106549c03d9c38de27ee535e007618d61b0931c0abdd778\
                2606a055f9ceacb46736078c8dab4f8799851a5c3160f7e6e0ff2ab3f8b1e64c\
                96c0c8bcbe9cb9978745358666facba7e98994f068ca0ce9088168965593ee38\
                0784d79cd810425a2969661f6327ba6f342f6814c4b06024f44c71ec5bed5d00\
                33ec4982f2ef5e26d9760088b1b9a364f1a83b92505186471f3550a0268ed31b\
                45a41774f9f93b58cafad00d60a8333980a46b4fda951ac3996c6df956246c14",
        });
    }

    #[test]
    fn wycheproof_tc11() {
        check_vector(Vector {
            message: "7878787878787878787878787878787878787878787878787878787878787878\
                7878787878787878787878787878787878787878787878787878787878787878\
                7878787878787878787878787878787878787878787878787878787878787878\
                7878787878787878787878787878787878787878787878787878787878787878\
                7878787878787878787878787878787878787878787878787878787878787878\
                787878787878787878787878787878787878787878787878787878787878",
            label: "",
            seed: "a4493a49258678f19fb264d668ebcff4ee8fed804010867cf528c3d00a47e56b",
            encoded: "00c73efb8111fbc2364bca0646781f7cc896734d320a25090266610fd0516439\
                7d026fce7db6685fdd775c8d54ef5cc9f10fc7b70be1a3e43b578ebe8ddc57d1\
                5f0b3bd65cba97115326674ebb5b760d6968a9b285d74afffbdd6c80b87f47fd\
                3334353992182e5b242d9d3586d2d7cd7b35fb4e314a28f7b5b53cfbddea6e93\
                2deb2ecb3d2b09d199883005c87b0adb3221967cb9fdb939aea55f3bdd03e436\
                bb1c553b81de17d3b1cadf4ade2b424b5327ce2c5da1d3026d40daa0b2102e49\
                3ac7289e3fc217b12a9190b2977905ea9795ff0dd30d3a83e5a4c1c113dab8d8\
                c1bb5b12b6221948b4da6eca0483e68cc71980296559cdbcfc3a94c2f0cf17f5",
        });
    }

    #[test]
    fn wycheproof_tc21() {
        check_vector(Vector {
            message: "313233343030",
            label: "",
            seed: "0000000000000000000000000000000000000000000000000000000000000000",
            encoded: "004a61d7c72b1d2d5f787d29920c1e752c0e674836a18c939925ac1298a06f26\
                b88e069b97072f4ae2e86ab49f8234744f94167576c5f588bc071ddd59846e32\
                5b2158a8906d5e2c2be001bac943ab9cab4063536e1c546b40221fdf8db031a4\
                bbe15f374423633701e04fe17c1d640b34f2e27b8f6aec00e24f1dcf50ad0920\
                b3b4e3c4fa0d93fd8adb0e88d71f4614d018149a59f6a5adbfba1bd000d0e7c4\
                9ad584ce97eece608fe0ed7f493162a4a9cbfccd935da0f8c3816090661597ac\
                eb554a67ca9f52a771d26b79bb0b58882c94fb37da5f1cceacbced4372168523\
                f4a8482ba3887a4aba03dad0440851e9de87b8037b7e8d3738a16233c24273fa",
        });
    }

    #[test]
    fn wycheproof_tc22() {
        check_vector(Vector {
            message: "313233343030",
            label: "",
            seed: "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
            encoded: "00153eaa72307495484bb3720108a1d8f8b70e051e3a949d4fdacc2017eb8a30\
                59fb592c9ed0033feae6bb1ab2135821275e5e82ce45695141cb130dbaaccc95\
                dc30553e7813efd2b87333944e1eede0cbca9e8f6f1fcb2660169b1a03c7ba79\
                8ebed0c41a6652e1b581bdf5220db71f5000e04027d267d8b92bf30ee94e6342\
                5923def48c0b2bc5af6da21e5245ff0d30e1a286f6a81b411c3ca3781e75019f\
                9fe63520c2ff651cc9aeb77d9e18a71f63842f9099d4e953e88796a80c7457ce\
                f02241b8f8ce5be72bc700c47997efa2983d21db583b10fa84727c8f321dca90\
                d8b2dba0fff370a5ad1476d5dba2b7c95747f779f275a0882a872c38ab0a46c0",
        });
    }

    #[test]
    fn message_too_long() {
        let message = [0u8; K - 2 * HLEN - 1];
        assert!(pad::<U32>(&message, None, &Sha256).is_none());
    }

    #[test]
    fn seed_differs_between_calls() {
        let first = to_bytes(&pad::<U32>(b"message", None, &Sha256).unwrap());
        let second = to_bytes(&pad::<U32>(b"message", None, &Sha256).unwrap());
        assert_ne!(unmask(&first).0, unmask(&second).0);
    }

    fn assert_round_trip<S: ArrayLength>(message: &[u8], label: Option<&[u8]>) {
        let padded = pad::<S>(message, label, &Sha256).expect("message fits");
        let decoded = decode(padded, label, &Sha256);
        assert_eq!(
            decoded.as_deref(),
            Some(message),
            "message length {}",
            message.len()
        );
    }

    /// Round-trips every message length that fits in `S`, and checks that the next one
    /// is rejected.
    fn round_trip_all_lengths<S: ArrayLength>() {
        let max_len = S::to_usize() * 8 - 2 * HLEN - 2;
        let message: Vec<u8> = (0..=max_len).map(|i| i as u8).collect();
        for len in 0..=max_len {
            assert_round_trip::<S>(&message[..len], None);
        }
        assert!(pad::<S>(&vec![0; max_len + 1], None, &Sha256).is_none());
    }

    #[test]
    fn round_trip_all_lengths_1024() {
        round_trip_all_lengths::<U16>();
    }

    #[test]
    fn round_trip_all_lengths_2048() {
        round_trip_all_lengths::<U32>();
    }

    #[test]
    fn round_trip_all_lengths_4096() {
        round_trip_all_lengths::<U64>();
    }

    #[test]
    fn round_trip_separator_like_messages() {
        // Bytes that match the padding (0x00) and separator (0x01) must survive.
        let messages: [&[u8]; 6] = [
            &[0x00],
            &[0x01],
            &[0x00, 0x00, 0x01],
            &[0x01, 0x00, 0x00],
            &[0x00; 190],
            &[0x01; 190],
        ];
        for message in messages {
            assert_round_trip::<U32>(message, None);
        }
    }

    #[test]
    fn round_trip_with_labels() {
        for label in [&b""[..], b"label", &[0x00; 100]] {
            assert_round_trip::<U32>(b"message", Some(label));
        }
    }

    #[test]
    fn missing_and_empty_labels_are_equivalent() {
        for (pad_label, decode_label) in [(None, Some(&b""[..])), (Some(&b""[..]), None)] {
            let padded = pad::<U32>(b"message", pad_label, &Sha256).unwrap();
            let decoded = decode(padded, decode_label, &Sha256);
            assert_eq!(decoded.as_deref(), Some(&b"message"[..]));
        }
    }

    #[test]
    fn decode_rejects_wrong_label() {
        let padded = pad::<U32>(b"message", Some(b"label"), &Sha256).unwrap();
        for label in [None, Some(&b"other"[..])] {
            assert!(decode(padded.clone(), label, &Sha256).is_none());
        }
    }

    #[test]
    fn decode_rejects_tampering() {
        let padded = pad::<U32>(b"message", None, &Sha256).unwrap();
        // One bit in each of the leading byte, the masked seed and the masked data block.
        // Limb 31 is the most significant.
        for (limb, bit) in [(31, 56), (30, 0), (0, 0)] {
            let mut tampered = padded.clone();
            tampered.limbs[limb] ^= 1 << bit;
            assert!(decode(tampered, None, &Sha256).is_none(), "limb {limb}");
        }
    }
}
