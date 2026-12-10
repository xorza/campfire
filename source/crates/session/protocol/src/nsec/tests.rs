use super::*;
use crate::harness::test_key::TestKey;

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
    assert_eq!(decode_nsec(text.as_bytes()).unwrap(), key);
    assert_eq!(
        decode_nsec(format!("  {}  ", text.trim()).as_bytes()).unwrap(),
        key
    );
    // NIP-19's example, in either case, and not in both.
    let example = "nsec1vl029mgpspedva04g90vltkh6fvh240zqtv9k0t9af8935ke9laqsnlfe5";
    let secret = "67dea2ed018072d675f5415ecfaed7d2597555e202d85b3d65ea4e58d2d92ffa";
    for text in [example.to_owned(), example.to_uppercase()] {
        let read = decode_nsec(text.as_bytes()).unwrap();
        assert_eq!(read.secret_key().display_secret().to_string(), secret);
        // The key writes back as the example, in lowercase.
        assert_eq!(*encode_nsec(&TestKey::signer(read)), format!("{example}\n"));
    }
    let mixed = format!("NSEC{}", &example[4..]);
    assert!(matches!(
        decode_nsec(mixed.as_bytes()),
        Err(NsecError::NotBech32)
    ));
    // An npub, a changed last character, one character short, a character out of the set, text
    // that is no key, the zero key, and bytes that are no text.
    let npub = b"npub1sg6plzptd64u62a878hep2kev88swjh3tw00gjsfl8f237lmu63q0uf63m";
    assert!(matches!(decode_nsec(npub), Err(NsecError::WrongPrefix)));
    let changed = format!("{}6", &example[..example.len() - 1]);
    assert!(matches!(
        decode_nsec(changed.as_bytes()),
        Err(NsecError::WrongChecksum)
    ));
    let short = &example[..example.len() - 1];
    assert!(matches!(
        decode_nsec(short.as_bytes()),
        Err(NsecError::NotBech32)
    ));
    let unknown = example.replacen('v', "b", 1);
    assert!(matches!(
        decode_nsec(unknown.as_bytes()),
        Err(NsecError::NotBech32)
    ));
    assert!(matches!(decode_nsec(b"secret"), Err(NsecError::NotBech32)));
    let mut zero = String::new();
    bech32::encode(NSEC, &[0; 32], &mut zero);
    assert!(matches!(
        decode_nsec(zero.as_bytes()),
        Err(NsecError::NotKey)
    ));
    assert!(matches!(
        decode_nsec(&[0xff, 0xfe]),
        Err(NsecError::NotText(_))
    ));
}
