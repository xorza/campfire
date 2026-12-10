use std::fmt;
use std::marker::PhantomData;

use sha2::{Digest, Sha256};

use crate::value32::{ContentMeaning, Value32};

/// The SHA-256 of bytes given in parts, as a file streams past, of the content meaning `K`.
pub struct ContentHasher<K> {
    hasher: Sha256,
    meaning: PhantomData<fn() -> K>,
}

impl<K: ContentMeaning> ContentHasher<K> {
    pub fn new() -> Self {
        Self {
            hasher: Sha256::new(),
            meaning: PhantomData,
        }
    }

    pub fn update(&mut self, bytes: &[u8]) -> &mut Self {
        self.hasher.update(bytes);
        self
    }

    /// The hash of every part given.
    pub fn finish(self) -> Value32<K> {
        Value32::new(self.hasher.finalize().into())
    }
}

impl<K: ContentMeaning> Default for ContentHasher<K> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K> fmt::Debug for ContentHasher<K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("ContentHasher").field(&self.hasher).finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::value32::Meaning;

    #[derive(Debug)]
    enum BlobMeaning {}

    impl Meaning for BlobMeaning {
        const NAME: &'static str = "Blob";
    }

    impl ContentMeaning for BlobMeaning {}

    #[test]
    fn a_hash_of_parts_is_the_hash_of_their_bytes_whole() {
        let mut hasher = ContentHasher::<BlobMeaning>::new();
        for part in [&b"a"[..], b"", b"bc"] {
            hasher.update(part);
        }
        assert_eq!(hasher.finish(), Value32::<BlobMeaning>::of(b"abc"));
        // No part is the hash of no byte, and an order of parts is their bytes' order.
        let none = ContentHasher::<BlobMeaning>::default().finish();
        assert_eq!(none, Value32::<BlobMeaning>::of(b""));
        let mut turned = ContentHasher::<BlobMeaning>::new();
        turned.update(b"bc").update(b"a");
        assert_eq!(turned.finish(), Value32::<BlobMeaning>::of(b"bca"));
    }
}
