use campfire_codec::{Binary, Json};

use super::*;
use crate::harness::test_key::TestKey;

#[test]
fn a_key_reads_and_writes_as_the_curves_own_and_refuses_no_point() {
    let curve = TestKey::of(3).x_only_public_key().0;
    let key = PublicKey::new(curve);
    // Its text is the curve's lowercase hex, which it parses back.
    let hex = curve.to_string();
    assert_eq!(key.to_string(), hex);
    assert_eq!(hex.len(), 64);
    assert_eq!(hex, hex.to_lowercase());
    assert_eq!(hex.parse::<PublicKey>(), Ok(key));
    // Its serde forms are the curve's: that text in JSON, the 32 bytes in the binary codec.
    assert_eq!(Json::write(&key), Json::write(&curve));
    assert_eq!(Json::write(&key), format!("\"{hex}\""));
    assert_eq!(Binary::encode(&key), Binary::encode(&curve));
    assert_eq!(Json::parse::<PublicKey>(&Json::write(&key)).unwrap(), key);
    assert_eq!(
        Binary::decode::<PublicKey>(&Binary::encode(&key)).unwrap(),
        key
    );
    // Its bytes are the curve's, and give it back.
    assert_eq!(key.to_bytes(), curve.to_byte_array());
    assert_eq!(PublicKey::from_bytes(&key.to_bytes()), Ok(key));
    // 32 bytes of 0xff are past the field's prime, the x of no point; nor is text of no hex one.
    assert_eq!(PublicKey::from_bytes(&[0xff; 32]), Err(PublicKeyError));
    assert_eq!("zz".parse::<PublicKey>(), Err(PublicKeyError));
}
