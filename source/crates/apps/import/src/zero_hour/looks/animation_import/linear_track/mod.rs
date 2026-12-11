/// The keys of one linear track: its first, its last, and each between that differs from a
/// neighbour, as a key equal to both lies on the line between them (09-zero-hour.md, A track
/// holds the keys a line needs).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LinearTrack<const N: usize> {
    pub(crate) frames: Vec<u32>,
    pub(crate) values: Vec<[f32; N]>,
}

impl<const N: usize> LinearTrack<N> {
    /// The track of `keys`, in rising frames, at least one. A key equal in every bit to the key
    /// before it and to the key after it is left out: by its bits, as `-0.0` is no `0.0` to
    /// whatever reads the file.
    pub(crate) fn of(keys: impl IntoIterator<Item = (u32, [f32; N])>) -> Self {
        let mut keys = keys.into_iter().peekable();
        let bits = |value: &[f32; N]| value.map(f32::to_bits);
        let mut track = Self {
            frames: Vec::new(),
            values: Vec::new(),
        };
        let mut before = None;
        while let Some((frame, value)) = keys.next() {
            let own = bits(&value);
            let between =
                before == Some(own) && keys.peek().is_some_and(|(_, next)| bits(next) == own);
            if !between {
                debug_assert!(
                    track.frames.last().is_none_or(|&last| last < frame),
                    "a track's keys rise"
                );
                track.frames.push(frame);
                track.values.push(value);
            }
            before = Some(own);
        }
        assert!(!track.frames.is_empty(), "a track has a key");
        track
    }
}

#[cfg(test)]
mod tests;
