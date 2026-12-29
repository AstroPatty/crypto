pub trait HashFunction {
    fn output_byte_size(&self) -> u64;
    fn hash(&self, message: &[u8]) -> Box<[u8]>;
}
