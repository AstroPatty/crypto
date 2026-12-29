use crate::hash::HashFunction;

pub fn mgf1<T: HashFunction>(seed: &[u8], output_len: u64, hash_function: &T) -> Option<Box<[u8]>> {
    let max_size = (2 << 32) * hash_function.output_byte_size();
    if output_len > max_size {
        return None;
    }
    let mut t: Vec<u8> = Vec::new();
    let nrounds = output_len.div_ceil(hash_function.output_byte_size());
    for i in 0..nrounds {
        let app = (i as u32).to_be_bytes();
        let to_hash = [seed, app.as_slice()].concat();
        let hash = hash_function.hash(&to_hash);
        t.extend_from_slice(&hash);
    }
    t.resize(output_len as usize, 0);
    Some(t.into_boxed_slice())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sha256::Sha256;

    // The ("bar", 50) output is a widely published MGF1-SHA256 test vector. The other
    // expected outputs were computed independently with Python's hashlib.

    fn mgf1_hex(seed: &[u8], output_len: u64) -> String {
        mgf1(seed, output_len, &Sha256)
            .expect("output length is within the limit")
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }

    #[test]
    fn zero_length_output() {
        assert_eq!(mgf1_hex(b"foo", 0), "");
    }

    #[test]
    fn single_block_output() {
        assert_eq!(
            mgf1_hex(b"foo", 32),
            "3bdaba83cff13337b323ac383ca3995863e922f511b931b9efd4e0118cfc70f0"
        );
    }

    #[test]
    fn partial_final_block() {
        assert_eq!(
            mgf1_hex(b"bar", 50),
            "382576a7841021cc28fc4c0948753fb8312090cea942ea4c4e735d10dc724b15\
             5f9f6069f289d61daca0cb814502ef04eae1"
        );
    }

    #[test]
    fn two_full_blocks() {
        assert_eq!(
            mgf1_hex(b"bar", 64),
            "382576a7841021cc28fc4c0948753fb8312090cea942ea4c4e735d10dc724b15\
             5f9f6069f289d61daca0cb814502ef04eae152ff9542f8127ff412e4f0ebde1b"
        );
    }

    #[test]
    fn multi_chunk_seed_and_multiple_blocks() {
        // A 100-byte seed means every hash input spans two 64-byte SHA-256 chunks.
        let seed = [b'a'; 100];
        assert_eq!(
            mgf1_hex(&seed, 96),
            "793d7f50119cace71f76588a1be6e6b84e5104236d5584f4bdccc5371061e24d\
             807e469e9602642e2020279cc2fe5b199f3740b021cfa59583b5a9f50d8ad1f1\
             153fa032d89af901c3c0c0961505df6fdac9d1069a9706422be6ffa0dcb7b47e"
        );
    }

    #[test]
    fn output_length_too_large() {
        assert!(mgf1(b"foo", u64::MAX, &Sha256).is_none());
    }
}
