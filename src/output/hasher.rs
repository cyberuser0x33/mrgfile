//! SHA3-256 helpers.

use crate::util::fmt::hex;
use sha3::{Digest, Sha3_256};

#[derive(Default)]
pub struct BodyHasher {
    inner: Sha3_256,
}

impl BodyHasher {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn update(&mut self, bytes: &[u8]) {
        self.inner.update(bytes);
    }

    pub fn finish_hex(self) -> String {
        hex(self.inner.finalize().as_slice())
    }
}

pub fn sha3_hex(bytes: &[u8]) -> String {
    let mut h = BodyHasher::new();
    h.update(bytes);
    h.finish_hex()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_vector() {
        // SHA3-256("") from FIPS 202 test vectors
        assert_eq!(sha3_hex(b""), "a7ffc6f8bf1ed76651c14756a061d662f580ff4de43b49fa82d80a4b80f8434a");
    }
}
