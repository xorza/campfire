//! The length of the original's music, MPEG audio of Layer III, by its frames' headers.

/// An MP3's length: the samples of each channel its frames hold, and their rate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Mp3Length {
    samples: u64,
    rate: u32,
}

/// A frame by its header: its bytes, its samples a channel and their rate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Mp3Frame {
    bytes: usize,
    samples: u64,
    rate: u32,
}

/// The bytes of a frame's header, and of an ID3v2 tag's.
const HEADER: usize = 4;
const TAG_HEADER: usize = 10;

/// The rates of Layer III's frames in thousands of bits a second, by a header's index from 1: of
/// MPEG-1, and of MPEG-2 and 2.5.
const BITRATES: [[u32; 14]; 2] = [
    [
        32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320,
    ],
    [8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160],
];

/// The sample rates of MPEG-1, by a header's index; MPEG-2's are half them and MPEG-2.5's a quarter.
const RATES: [u32; 3] = [44_100, 48_000, 32_000];

impl Mp3Length {
    /// The length of the file of `bytes`, of the frames from its first, past an ID3v2 tag, to the
    /// last one its bytes hold whole, as a tag after them is no frame; none for a file that starts
    /// with none, or of frames of two rates.
    pub(crate) fn read(bytes: &[u8]) -> Option<Self> {
        let tag = bytes.first_chunk::<TAG_HEADER>();
        let mut rest = match tag.filter(|tag| tag.starts_with(b"ID3")) {
            // A tag's size is of four bytes of seven bits each.
            Some(&[.., a, b, c, d]) => {
                let size = [a, b, c, d].map(|byte| usize::from(byte & 0x7f));
                let size = size.into_iter().fold(0, |size, bits| (size << 7) | bits);
                bytes.get(TAG_HEADER + size..)?
            }
            None => bytes,
        };
        let first = Mp3Frame::read(rest)?;
        let mut length = Self {
            samples: 0,
            rate: first.rate,
        };
        while let Some(frame) = Mp3Frame::read(rest) {
            let Some(next) = rest.get(frame.bytes..) else {
                break;
            };
            if frame.rate != length.rate {
                return None;
            }
            length.samples += frame.samples;
            rest = next;
        }
        Some(length)
    }

    /// It in milliseconds, rounded down.
    pub(crate) fn millis(self) -> u64 {
        self.samples * 1000 / u64::from(self.rate)
    }
}

impl Mp3Frame {
    /// The frame of the header `bytes` start with; none for no header of Layer III, or of a free or
    /// a wrong bit rate.
    fn read(bytes: &[u8]) -> Option<Self> {
        let header = u32::from_be_bytes(*bytes.first_chunk::<HEADER>()?);
        let field = |shift: u32, bits: u32| (header >> shift) & ((1 << bits) - 1);
        if field(21, 11) != 0x7ff || field(17, 2) != 0b01 {
            return None;
        }
        // The rates of MPEG-1, 2 and 2.5, each its share of MPEG-1's, and whether it is MPEG-1.
        let (divisor, first) = match field(19, 2) {
            0b11 => (1, true),
            0b10 => (2, false),
            0b00 => (4, false),
            _ => return None,
        };
        let at = |field: u32| usize::try_from(field).expect("a header's field fits usize");
        let bitrate = BITRATES[usize::from(!first)].get(at(field(12, 4)).checked_sub(1)?)?;
        let rate = RATES.get(at(field(10, 2)))? / divisor;
        let samples: u32 = if first { 1152 } else { 576 };
        let bytes = samples / 8 * bitrate * 1000 / rate + field(9, 1);
        Some(Self {
            bytes: at(bytes),
            samples: samples.into(),
            rate,
        })
    }
}

#[cfg(test)]
pub(crate) mod samples {
    /// An MP3 of `count` silent frames of MPEG-1 at 44.1 kHz and 128 kbit/s, 417 bytes each.
    pub(crate) fn mp3(count: usize) -> Vec<u8> {
        let mut frame = vec![0; 417];
        frame[..4].copy_from_slice(&[0xff, 0xfb, 0x90, 0x00]);
        frame.repeat(count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_mp3s_length_is_its_whole_frames() {
        // 100 frames of 1152 samples at 44.1 kHz: 115 200 000 / 44 100 = 2612.2 ms.
        let file = samples::mp3(100);
        let length = Mp3Length::read(&file).unwrap();
        assert_eq!((length.samples, length.rate), (115_200, 44_100));
        assert_eq!(length.millis(), 2612);
        // A tag before them of 1 << 7 | 2 = 130 bytes past its header, and one after them, count for
        // none; a frame cut short counts for none.
        let mut tagged = b"ID3\x03\x00\x00\x00\x00\x01\x02".to_vec();
        tagged.extend([0; 130]);
        tagged.extend(&file);
        tagged.extend(b"TAG");
        assert_eq!(Mp3Length::read(&tagged), Some(length));
        let cut = Mp3Length::read(&file[..file.len() - 1]).unwrap();
        assert_eq!(cut.samples, 99 * 1152);
        // A padded frame is a byte longer: 144 × 128000 / 44100 = 417, and 418.
        let frame = |header: [u8; 4]| Mp3Frame::read(&header).unwrap();
        assert_eq!(frame([0xff, 0xfb, 0x90, 0x00]).bytes, 417);
        assert_eq!(frame([0xff, 0xfb, 0x92, 0x00]).bytes, 418);
        // MPEG-2 at 22.05 kHz and 64 kbit/s: 72 × 64000 / 22050 = 208 bytes of 576 samples.
        let half = Mp3Frame {
            bytes: 208,
            samples: 576,
            rate: 22_050,
        };
        assert_eq!(frame([0xff, 0xf3, 0x80, 0x00]), half);
        // No frame, Layer II, a free bit rate, a reserved rate, and frames of two rates are refused.
        for wrong in [
            b"RIFF".to_vec(),
            vec![0xff, 0xfd, 0x90, 0x00],
            vec![0xff, 0xfb, 0x00, 0x00],
            vec![0xff, 0xfb, 0x9c, 0x00],
            Vec::new(),
        ] {
            assert_eq!(Mp3Length::read(&wrong), None);
        }
        let mut two = samples::mp3(1);
        let mut other = vec![0; 384];
        other[..4].copy_from_slice(&[0xff, 0xfb, 0x94, 0x00]);
        two.extend(other);
        assert_eq!(Mp3Length::read(&two), None);
    }
}
