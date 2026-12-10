use std::io::{self, BufReader, Read};
use std::ops::ControlFlow;

use campfire_common::{DomainHasher, HashDomain, Meaning, Value32};

use crate::session_log::journal::error::{JournalStreamError, NotJournal};

/// Starts the hash of every frame, so no other BLAKE3 use can produce one.
const FRAME_DOMAIN: HashDomain<FrameHash> = HashDomain::new("campfire/journal-frame/v1");
/// The longest record a frame holds: a longer length is a torn or corrupted frame.
pub(crate) const MAX_RECORD: usize = 16 << 20;
const LEN_BYTES: usize = size_of::<u32>();
const HASH_BYTES: usize = 32;
/// The bytes a stream reads from its reader at once, so the frames of many ticks take one read
/// and not two each.
const READ_BUFFER: usize = 64 << 10;

/// A frame's hash: the BLAKE3 of the frame domain and its record.
pub(crate) type FrameHash = Value32<FrameHashMeaning>;

/// The meaning of a `FrameHash`.
#[derive(Debug)]
pub(crate) enum FrameHashMeaning {}

impl Meaning for FrameHashMeaning {
    const NAME: &'static str = "FrameHash";
}

/// A journal's framing: after its tag, each frame is a `u32` length, the record's bytes, and the
/// 32-byte BLAKE3 of `domain ‖ record`, as `LevelDB` frames its log with a hash in place of its
/// CRC32C. `stream` is the one reader of it: its read stops at the first frame that is short,
/// longer than `MAX_RECORD`, or whose hash fails, as a crash tears at most the frames being
/// written, and the journal is cut there.
#[derive(Debug)]
pub struct JournalFrames;

impl JournalFrames {
    /// Starts every journal and states its version, so other bytes are refused at once.
    pub const TAG: &'static [u8] = b"campfire/journal/v4";

    /// Reads the whole frames of the journal `reader` gives, in order, one at a time, and gives
    /// each record to `visit`: the read stops at the first frame that is short, too long, or
    /// whose hash fails, and at the record `visit` breaks on, past which it reads nothing. The
    /// memory it takes is one record's and a buffer of `READ_BUFFER` bytes, so a frame's length
    /// and its record cost no read of their own. What it gives back is the bytes the tag and
    /// the whole frames take, the length to cut the journal to. An error for a reader that fails, and
    /// `NotJournal` for bytes that do not start with the journal's tag.
    pub fn stream(
        reader: impl Read,
        visit: &mut dyn FnMut(&[u8]) -> ControlFlow<()>,
    ) -> Result<u64, JournalStreamError> {
        let mut reader = BufReader::with_capacity(READ_BUFFER, reader);
        let mut tag = [0; Self::TAG.len()];
        if !read_whole(&mut reader, &mut tag)? || tag != *Self::TAG {
            return Err(NotJournal.into());
        }
        let len_of = |bytes: usize| u64::try_from(bytes).expect("a length fits u64");
        let mut whole = len_of(Self::TAG.len());
        let mut record = Vec::new();
        loop {
            let mut len = [0; LEN_BYTES];
            if !read_whole(&mut reader, &mut len)? {
                return Ok(whole);
            }
            let len = usize::try_from(u32::from_le_bytes(len)).expect("u32 fits usize");
            if len > MAX_RECORD {
                return Ok(whole);
            }
            record.resize(len + HASH_BYTES, 0);
            if !read_whole(&mut reader, &mut record)? {
                return Ok(whole);
            }
            let (body, written) = record.split_at(len);
            if written != hash(body).as_bytes() {
                return Ok(whole);
            }
            whole += len_of(LEN_BYTES + len + HASH_BYTES);
            if visit(body).is_break() {
                return Ok(whole);
            }
        }
    }
}

/// Fills `buffer` from `reader`; whether it held that many bytes, none when it ends before.
fn read_whole(reader: &mut impl Read, buffer: &mut [u8]) -> Result<bool, JournalStreamError> {
    match reader.read_exact(buffer) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => Ok(false),
        Err(error) => Err(JournalStreamError::Read(error)),
    }
}

/// The bytes a frame takes beside its record: its length and its hash.
pub(crate) const FRAME_OVERHEAD: usize = LEN_BYTES + HASH_BYTES;

/// Appends the frame of `record`, the bytes `out` holds from `start`, in place: its length
/// before it, its hash after it.
pub(crate) fn seal(out: &mut Vec<u8>, start: usize) {
    let len = out.len() - start - LEN_BYTES;
    debug_assert!(
        len <= MAX_RECORD,
        "a journal record of {len} bytes, past the bound its log's terms keep"
    );
    let len_bytes = u32::try_from(len).expect("a record within the bound fits u32");
    out[start..start + LEN_BYTES].copy_from_slice(&len_bytes.to_le_bytes());
    let hash = hash(&out[start + LEN_BYTES..]);
    out.extend_from_slice(hash.as_bytes());
}

/// Where a frame's record starts in `out`: its length's place is held first.
pub(crate) fn open(out: &mut Vec<u8>) -> usize {
    let start = out.len();
    out.extend_from_slice(&[0; LEN_BYTES]);
    start
}

/// The hash of the frame of `record`.
pub(crate) fn hash(record: &[u8]) -> FrameHash {
    let mut hasher = DomainHasher::new(FRAME_DOMAIN);
    hasher.update(record);
    hasher.finish()
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use std::ops::{ControlFlow, Range};

    use crate::session_log::journal::error::{JournalStreamError, NotJournal};
    use crate::session_log::journal::journal_frames::{HASH_BYTES, JournalFrames, LEN_BYTES};

    /// The records of the whole frames of a journal a test holds in memory, found at once
    /// through `JournalFrames::stream`: where each frame ends in the journal's bytes, of which
    /// each record is a part.
    #[derive(Debug)]
    pub struct JournalRecords<'a> {
        bytes: &'a [u8],
        /// Where each whole frame ends in `bytes`.
        ends: Vec<usize>,
    }

    /// A record of a journal, and the bytes of the file its frame takes.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct FramedRecord<'a> {
        pub record: &'a [u8],
        pub frame: Range<usize>,
    }

    impl<'a> JournalRecords<'a> {
        /// The records of the whole frames of `bytes`; an error when they do not start with the
        /// journal's tag.
        pub fn read(bytes: &'a [u8]) -> Result<Self, NotJournal> {
            let mut ends = Vec::new();
            let mut end = JournalFrames::TAG.len();
            let streamed = JournalFrames::stream(bytes, &mut |record| {
                end += LEN_BYTES + record.len() + HASH_BYTES;
                ends.push(end);
                ControlFlow::Continue(())
            });
            match streamed {
                Ok(_) => Ok(Self { bytes, ends }),
                Err(JournalStreamError::NotJournal(error)) => Err(error),
                Err(JournalStreamError::Read(error)) => {
                    unreachable!("a read of bytes in memory fails: {error}")
                }
            }
        }

        /// Each record with the bytes of the file its frame takes, in order.
        pub fn frames(&self) -> impl ExactSizeIterator<Item = FramedRecord<'a>> + '_ {
            let bytes = self.bytes;
            (0..self.ends.len()).map(move |at| {
                let start = (at.checked_sub(1))
                    .map_or(JournalFrames::TAG.len(), |before| self.ends[before]);
                let frame = start..self.ends[at];
                FramedRecord {
                    record: &bytes[frame.start + LEN_BYTES..frame.end - HASH_BYTES],
                    frame,
                }
            })
        }

        /// Each record, in order.
        pub fn records(&self) -> impl ExactSizeIterator<Item = &'a [u8]> + '_ {
            self.frames().map(|framed| framed.record)
        }

        /// How many bytes the tag and the whole frames take: the length to cut the journal to.
        pub fn whole(&self) -> usize {
            self.ends
                .last()
                .copied()
                .unwrap_or(JournalFrames::TAG.len())
        }
    }
}
