use campfire_client_files::SoundPick;

/// The file a sound's play draws next: the last drawn, none before the first.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct FilePick {
    pub(super) last: Option<usize>,
}

impl FilePick {
    /// The file of `count` a play draws, `drawn` a place below `count` at random: of a random
    /// pick, the drawn one, the next one in place of the last drawn of a list of more than two, as
    /// `AudioEventRTS::generateFilename` draws it; of a pick in turn, the one after the last.
    pub(super) fn next(&mut self, pick: SoundPick, count: usize, drawn: usize) -> usize {
        debug_assert!(drawn < count, "a place among the files");
        let at = match (pick, self.last) {
            (SoundPick::InTurn, Some(last)) => (last + 1) % count,
            (SoundPick::InTurn, None) => 0,
            (SoundPick::Random, last) if last == Some(drawn) && count > 2 => (drawn + 1) % count,
            (SoundPick::Random, _) => drawn,
        };
        self.last = Some(at);
        at
    }
}
