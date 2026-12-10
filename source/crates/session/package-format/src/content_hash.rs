use campfire_common::{ContentMeaning, Meaning, Value32};

/// The SHA-256 of a file's bytes, as a package's index lists each file's, and as a Blossom server
/// names a blob (05-protocol-spec.md, Hashes, ids and keys).
pub type ContentHash = Value32<ContentHashMeaning>;

/// The meaning of a `ContentHash`.
#[derive(Debug)]
pub enum ContentHashMeaning {}

impl Meaning for ContentHashMeaning {
    const NAME: &'static str = "ContentHash";
}

impl ContentMeaning for ContentHashMeaning {}
