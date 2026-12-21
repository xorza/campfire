use std::array;

use super::*;
use crate::harness::test_key::TestKey;

/// The signer of the key `bytes` hold, of a fixed entropy.
fn decode(bytes: &[u8]) -> Result<Signer, NsecError> {
    decode_nsec(bytes, Entropy::Fixed(0))
}

#[test]
fn a_key_round_trips_and_what_is_no_nsec_is_refused() {
    let key = TestKey::of(7);
    let text = encode_nsec(&TestKey::signer(key));
    assert!(
        text.starts_with("nsec1") && text.ends_with('\n'),
        "{}",
        *text
    );
    // 63 characters, 4 + 1 + 52 + 6, and the newline, in the buffer sized for them; a key file
    // may hold 126 bytes.
    assert_eq!((text.len(), text.capacity()), (64, 64));
    assert_eq!(MAX_NSEC_FILE_LEN, 126);
    // The key goes into a signer of the entropy given, which signs as the key.
    let public = key.x_only_public_key().0;
    let read = decode_nsec(text.as_bytes(), Entropy::Fixed(3)).unwrap();
    assert_eq!(read.public_key(), public);
    assert!(matches!(read.entropy(), Entropy::Fixed(3)));
    let spaced = format!("  {}  ", text.trim());
    assert_eq!(decode(spaced.as_bytes()).unwrap().public_key(), public);
    // NIP-19's example, in either case, and not in both.
    let example = "nsec1vl029mgpspedva04g90vltkh6fvh240zqtv9k0t9af8935ke9laqsnlfe5";
    let secret = "67dea2ed018072d675f5415ecfaed7d2597555e202d85b3d65ea4e58d2d92ffa";
    for text in [example.to_owned(), example.to_uppercase()] {
        let read = decode(text.as_bytes()).unwrap();
        let secret: [u8; 32] =
            array::from_fn(|at| u8::from_str_radix(&secret[2 * at..2 * at + 2], 16).unwrap());
        assert_eq!(*read.secret_bytes(), secret);
        // The key writes back as the example, in lowercase.
        assert_eq!(*encode_nsec(&read), format!("{example}\n"));
    }
    let mixed = format!("NSEC{}", &example[4..]);
    assert!(matches!(
        decode(mixed.as_bytes()),
        Err(NsecError::NotBech32)
    ));
    // An npub, a changed last character, one character short, a character out of the set, text
    // that is no key, the zero key, and bytes that are no text.
    let npub = b"npub1sg6plzptd64u62a878hep2kev88swjh3tw00gjsfl8f237lmu63q0uf63m";
    assert!(matches!(decode(npub), Err(NsecError::WrongPrefix)));
    let changed = format!("{}6", &example[..example.len() - 1]);
    assert!(matches!(
        decode(changed.as_bytes()),
        Err(NsecError::WrongChecksum)
    ));
    let short = &example[..example.len() - 1];
    assert!(matches!(
        decode(short.as_bytes()),
        Err(NsecError::NotBech32)
    ));
    let unknown = example.replacen('v', "b", 1);
    assert!(matches!(
        decode(unknown.as_bytes()),
        Err(NsecError::NotBech32)
    ));
    assert!(matches!(decode(b"secret"), Err(NsecError::NotBech32)));
    let mut zero = String::new();
    bech32::encode(NSEC, &[0; 32], &mut zero);
    assert!(matches!(decode(zero.as_bytes()), Err(NsecError::NotKey)));
    assert!(matches!(decode(&[0xff, 0xfe]), Err(NsecError::NotText(_))));
}

#[test]
fn a_new_signer_takes_the_key_of_its_entropy() {
    // A fixed entropy fills 32 bytes of its byte, the key of 9, and stays the signer's own.
    let made = Signer::generate(Entropy::Fixed(9));
    assert_eq!(made.public_key(), TestKey::of(9).x_only_public_key().0);
    assert!(matches!(made.entropy(), Entropy::Fixed(9)));
}
