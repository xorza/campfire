use campfire_codec::BinaryError;

use super::*;
use crate::seed_chain::segment_count::SegmentCount;

#[test]
fn a_private_record_round_trips_and_other_bytes_are_refused() {
    let private = SessionPrivate {
        seed_chain: SeedChain::new([9; 32], SegmentCount::new(1024).unwrap()),
    };
    // A buffer that held other bytes is cleared first, so the file decodes.
    let mut bytes = vec![9; 3];
    private.encode(&mut bytes);
    assert_eq!(SessionPrivate::decode(&bytes), Ok(private));
    assert_eq!(
        SessionPrivate::decode(&bytes[1..]),
        Err(TaggedError::OtherTag)
    );
    assert!(matches!(
        SessionPrivate::decode(&bytes[..bytes.len() - 1]),
        Err(TaggedError::Value(_))
    ));
    assert_eq!(
        SessionPrivate::decode(&[bytes.as_slice(), &[0]].concat()),
        Err(TaggedError::Value(BinaryError::NotCanonical))
    );
    // The chain's length is the record's last value, 1,024 as the varint 0x80 0x08, the most a
    // session has. A record of 1,025, 0x81 0x08, of u32::MAX or of no segment is refused as it
    // decodes, before a seed is hashed; one of a single segment is taken.
    let (front, len) = bytes.split_at(bytes.len() - 2);
    assert_eq!(len, [0x80, 0x08]);
    let with_len = |len: &[u8]| SessionPrivate::decode(&[front, len].concat());
    for past in [&[0x81, 0x08][..], &[0xFF, 0xFF, 0xFF, 0xFF, 0x0F], &[0]] {
        assert!(matches!(
            with_len(past),
            Err(TaggedError::Value(BinaryError::Malformed(_)))
        ));
    }
    assert_eq!(
        with_len(&[1]),
        Ok(SessionPrivate {
            seed_chain: SeedChain::new([9; 32], SegmentCount::MIN),
        })
    );
    assert_eq!(
        [0, 1, 1024, 1025].map(|len| SegmentCount::new(len).map(SegmentCount::get)),
        [None, Some(1), Some(1024), None]
    );
    assert_eq!(
        (SegmentCount::MIN.get(), SegmentCount::MAX.get()),
        (1, 1024)
    );
}
