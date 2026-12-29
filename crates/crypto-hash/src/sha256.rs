use crate::constants::{H, K};
use crate::hash::HashFunction;

fn print_hex(msg: &[u32]) {
    for byte in msg {
        print!("{:x} ", byte);
    }
    print!("\n");
}

pub struct Sha256;
impl HashFunction for Sha256 {
    fn output_byte_size(&self) -> u64 {
        32
    }

    fn hash(&self, message: &[u8]) -> Box<[u8]> {
        let result = sha256_impl(message);
        let bytes: Vec<u8> = result.iter().flat_map(|&num| num.to_be_bytes()).collect();
        bytes.into_boxed_slice()
    }
}

fn sha256_impl(message: &[u8]) -> [u32; 8] {
    let padded = pad(&message);
    let (chunks, rem) = padded.as_chunks::<64>();
    let mut state: [u32; 8] = H.clone();

    for c in chunks {
        let stretched = stretch(c);
        let result = do_rounds(&stretched, &state);
        state = std::array::from_fn(|i| result[i].wrapping_add(state[i]));
    }

    state
}

fn pad(message: &[u8]) -> Box<[u8]> {
    let nbits: u64 = message.len() as u64 * 8;
    let rem = 512 - (nbits % 512);
    let pad = if rem < 65 { rem + 512 } else { rem }; // not: pad will always be a multiple of 8 by
    let pad_length = (pad / 8) as usize;

    let mut padding: Vec<u8> = vec![0; pad_length];
    padding[0] = 1 << 7;
    padding[pad_length - 8..pad_length].copy_from_slice(&nbits.to_be_bytes());
    let mut msg = Vec::from(message);

    msg.extend(&padding);
    msg.into()
}

fn stretch(message: &[u8; 64]) -> [u32; 64] {
    let mut words: [u32; 64] = [0; 64];
    let (chunks, _remainder) = message.as_chunks::<4>();
    let message_: [u32; 16] = std::array::from_fn(|i| u32::from_be_bytes(chunks[i]));
    words[0..16].copy_from_slice(&message_[0..]);

    for i in 16..=63 {
        let wt2 = words[i - 2];
        let wt7 = words[i - 7];
        let wt15 = words[i - 15];
        let wt16 = words[i - 16];
        words[i] = sigma1(wt2)
            .wrapping_add(wt7)
            .wrapping_add(sigma0(wt15))
            .wrapping_add(wt16);
    }
    words
}

fn do_rounds(message: &[u32; 64], input_state: &[u32; 8]) -> [u32; 8] {
    let mut state = input_state.clone();
    for (i, &word) in message.iter().enumerate() {
        let t1_val = t1(word, &state, K[i]);
        let t2_val = t2(&state);
        state.rotate_right(1);
        state[4] = state[4].wrapping_add(t1_val);
        state[0] = t1_val.wrapping_add(t2_val);
    }
    state
}

fn t1(word: u32, constants: &[u32; 8], kt: u32) -> u32 {
    constants[7]
        .wrapping_add(Sigma1(constants))
        .wrapping_add(Ch(constants))
        .wrapping_add(kt)
        .wrapping_add(word)
}

fn t2(constants: &[u32; 8]) -> u32 {
    Sigma0(constants).wrapping_add(Maj(constants))
}

fn sigma0(val: u32) -> u32 {
    val.rotate_right(7) ^ val.rotate_right(18) ^ (val >> 3)
}

fn sigma1(val: u32) -> u32 {
    val.rotate_right(17) ^ val.rotate_right(19) ^ (val >> 10)
}

fn Sigma0(constants: &[u32; 8]) -> u32 {
    let a = constants[0];
    a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22)
}

fn Sigma1(constants: &[u32; 8]) -> u32 {
    let value = constants[4];
    value.rotate_right(6) ^ value.rotate_right(11) ^ value.rotate_right(25)
}

fn Ch(constants: &[u32; 8]) -> u32 {
    let e = constants[4];
    let f = constants[5];
    let g = constants[6];
    (e & f) ^ (!e & g)
}

fn Maj(constants: &[u32]) -> u32 {
    let a = constants[0];
    let b = constants[1];
    let c = constants[2];
    (a & b) ^ (a & c) ^ (b & c)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Expected digests are the published SHA-256 test vectors (FIPS 180-2 / NIST examples).

    #[test]
    fn empty_message() {
        let expected = [
            0xe3b0c442, 0x98fc1c14, 0x9afbf4c8, 0x996fb924, 0x27ae41e4, 0x649b934c, 0xa495991b,
            0x7852b855,
        ];
        assert_eq!(sha256_impl(b""), expected);
    }

    #[test]
    fn abc() {
        let expected = [
            0xba7816bf, 0x8f01cfea, 0x414140de, 0x5dae2223, 0xb00361a3, 0x96177a9c, 0xb410ff61,
            0xf20015ad,
        ];
        assert_eq!(sha256_impl(b"abc"), expected);
    }

    #[test]
    fn two_chunks_448_bit_message() {
        let message = b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq";
        let expected = [
            0x248d6a61, 0xd20638b8, 0xe5c02693, 0x0c3e6039, 0xa33ce459, 0x64ff2167, 0xf6ecedd4,
            0x19db06c1,
        ];
        assert_eq!(sha256_impl(message), expected);
    }

    #[test]
    fn two_chunks_896_bit_message() {
        let message = b"abcdefghbcdefghicdefghijdefghijkefghijklfghijklmghijklmn\
                        hijklmnoijklmnopjklmnopqklmnopqrlmnopqrsmnopqrstnopqrstu";
        let expected = [
            0xcf5b16a7, 0x78af8380, 0x036ce59e, 0x7b049237, 0x0b249b11, 0xe8f07a51, 0xafac4503,
            0x7afee9d1,
        ];
        assert_eq!(sha256_impl(message), expected);
    }

    #[test]
    fn many_chunks_million_a() {
        let message = vec![b'a'; 1_000_000];
        let expected = [
            0xcdc76e5c, 0x9914fb92, 0x81a1c7e2, 0x84d73e67, 0xf1809a48, 0xa497200e, 0x046d39cc,
            0xc7112cd0,
        ];
        assert_eq!(sha256_impl(&message), expected);
    }
}
