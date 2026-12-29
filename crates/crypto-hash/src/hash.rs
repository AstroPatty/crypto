pub(crate) trait HashFunction {
    const OUTPUT_BYTE_SIZE: u64;
    fn hash(&self, message: &[u8]) -> Box<[u8]>;
}
