use campfire_codec::Json;

use crate::main_key::MainKey;
use crate::trimmed_text::error::TrimmedTextError;
use crate::trimmed_text::{ChatText, PlayerName};

#[test]
fn a_text_is_trimmed_and_holds_one_to_its_most_characters_and_no_control() {
    assert_eq!(ChatText::new("  gg wp ").unwrap().as_str(), "gg wp");
    assert_eq!(ChatText::new(" \t ").unwrap_err(), TrimmedTextError::Empty);
    // 255 characters of two bytes each read; 256 do not.
    let most = "é".repeat(255);
    assert_eq!(ChatText::new(&most).unwrap().as_str(), most);
    let past = "é".repeat(256);
    assert_eq!(ChatText::new(&past).unwrap_err(), TrimmedTextError::TooLong);
    assert_eq!(
        ChatText::new("a\nb").unwrap_err(),
        TrimmedTextError::Control
    );
    // A name holds 32 at the most.
    assert_eq!(PlayerName::MOST_CHARS, 32);
    assert!(PlayerName::new(&"a".repeat(32)).is_ok());
    assert_eq!(
        PlayerName::new(&"a".repeat(33)).unwrap_err(),
        TrimmedTextError::TooLong
    );
    // A peer's text is checked as it is read.
    assert!(Json::parse::<ChatText>("\"a\\u0007\"").is_err());
    let read = Json::parse::<ChatText>("\" hi \"").unwrap();
    assert_eq!(read.as_str(), "hi");
}

#[test]
fn a_key_s_name_is_its_npub_s_start() {
    // NIP-19's example key, whose npub is
    // npub10elfcs4fr0l0r8af98jlmgdh9c8tcxjvz9qkw038js35mp4dma8qzvjptg.
    let key = MainKey::of_hex("7e7e9c42a91bfef19fa929e5fda1b72e0ebc1a4c1141673e2794234d86addf4e");
    assert_eq!(PlayerName::of_key(&key).as_str(), "npub10elfcs4");
}
