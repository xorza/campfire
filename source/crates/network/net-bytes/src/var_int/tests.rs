use crate::reader::Reader;
use crate::serialization_error::SerializationError;
use crate::var_int::{VarInt, VarIntRange};
use crate::writer::WriteInteger;

/// The value `encoded` reads as.
fn read(encoded: &[u8]) -> Result<u64, SerializationError> {
    let mut reader = Reader::from(encoded.to_vec());
    reader.read_varint().map(VarInt::get)
}

/// The smallest and the largest value of each length is written in that length and reads back,
/// 2^62 - 1, the largest of all, among them; 2^62 and every value past it is no varint, so none
/// is written with its top bits lost.
#[test]
fn each_lengths_bounds_round_trip_and_a_value_past_the_most_is_refused() {
    let bounds: [(u64, u64, usize); 4] = [
        (0, 63, 1),
        (64, 16_383, 2),
        (16_384, (1 << 30) - 1, 4),
        (1 << 30, (1 << 62) - 1, 8),
    ];
    for (smallest, largest, len) in bounds {
        for value in [smallest, largest] {
            let varint = VarInt::try_from(value).unwrap();
            assert_eq!(varint.encoded_len(), len, "{value}");
            let mut writer = vec![];
            writer.write_varint(varint);
            assert_eq!(writer.len(), len, "{value}");
            assert_eq!(read(&writer), Ok(value));
        }
    }
    assert_eq!(VarInt::try_from((1_u64 << 62) - 1), Ok(VarInt::MAX));
    for past in [1_u64 << 62, (1 << 62) + (1 << 40), u64::MAX] {
        assert_eq!(VarInt::try_from(past), Err(VarIntRange), "{past}");
    }
    // A width below 64 bits is a varint whole, and a buffer's length one.
    assert_eq!(VarInt::from(u16::MAX).get(), 65_535);
    assert_eq!(VarInt::from(u32::MAX).get(), 4_294_967_295);
    assert_eq!(VarInt::from_u32(7), VarInt::from(7_u32));
    assert_eq!(VarInt::of_len(300).get(), 300);
}

/// The sample encodings of RFC 9000, appendix A.1, whose variable-length integer this is. RFC
/// 9000 reads a value in more bytes than it needs, as its two-byte `0x4025` for 37; the stack
/// refuses each such encoding, the largest value of each length one length longer among them,
/// and reads the smallest value of each length.
#[test]
fn each_encoding_matches_the_one_of_rfc_9000() {
    let samples: [(&[u8], u64); 4] = [
        (&[0x25], 37),
        (&[0x7b, 0xbd], 15_293),
        (&[0x9d, 0x7f, 0x3e, 0x7d], 494_878_333),
        (
            &[0xc2, 0x19, 0x7c, 0x5e, 0xff, 0x14, 0xe8, 0x8c],
            151_288_809_941_952_652,
        ),
    ];
    for (encoded, value) in samples {
        let mut writer = vec![];
        writer.write_varint(VarInt::try_from(value).unwrap());
        assert_eq!(writer, encoded, "{value}");
        assert_eq!(read(encoded), Ok(value));
    }
    let longer: [&[u8]; 4] = [
        &[0x40, 0x25],
        &[0x40, 0x3f],
        &[0x80, 0x00, 0x3f, 0xff],
        &[0xc0, 0x00, 0x00, 0x00, 0x3f, 0xff, 0xff, 0xff],
    ];
    for encoded in longer {
        assert_eq!(
            read(encoded),
            Err(SerializationError::NotCanonical),
            "{encoded:x?}"
        );
    }
    let smallest: [(&[u8], u64); 3] = [
        (&[0x40, 0x40], 64),
        (&[0x80, 0x00, 0x40, 0x00], 16_384),
        (
            &[0xc0, 0x00, 0x00, 0x00, 0x40, 0x00, 0x00, 0x00],
            1_073_741_824,
        ),
    ];
    for (encoded, value) in smallest {
        assert_eq!(read(encoded), Ok(value));
    }
}
