/// `bytes` as the game reads its one-byte text: each byte the character of its code, as Latin-1
/// gives it.
pub(crate) fn text(bytes: &[u8]) -> String {
    bytes.iter().map(|&byte| char::from(byte)).collect()
}
