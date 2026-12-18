use std::collections::VecDeque;
use std::time::Duration;

use campfire_common::PackageFingerprint;
use campfire_protocol::LobbyLine;

/// The lines of chat the lobby holds, the oldest first: at most `MOST`, the oldest dropped past
/// them, as Zero Hour's lobby's chat keeps its newest 100; each once, of the relays that pass it,
/// and none within `TALK_INTERVAL` of its author's last it holds (05-protocol-spec.md, A line of
/// chat is an ephemeral event; 02-engine-core.md, One subscription reads the lobby).
#[derive(Debug, Default)]
pub(crate) struct LobbyLines {
    held: VecDeque<HeardLine>,
}

/// A line the lobby holds, and when it heard it, in the shell's real time.
#[derive(Debug)]
struct HeardLine {
    line: LobbyLine,
    heard_at: Duration,
}

impl LobbyLines {
    /// The most lines it holds.
    pub(crate) const MOST: usize = 100;

    /// The least time between two lines of one player that both show: Source SDK 2013's
    /// `talk_interval` of 0.66 s, as a match's server paces its chat.
    pub(crate) const TALK_INTERVAL: Duration = Duration::from_millis(660);

    /// Takes `line` if it is of the lobby of `mode`, held not already, and heard at `heard_at`,
    /// in the shell's real time, `TALK_INTERVAL` or more after its author's last it holds;
    /// whether it took it.
    pub(crate) fn take(
        &mut self,
        line: LobbyLine,
        mode: PackageFingerprint,
        heard_at: Duration,
    ) -> bool {
        if line.mode() != mode {
            return false;
        }
        let id = line.event().id();
        if self.held.iter().any(|held| held.line.event().id() == id) {
            return false;
        }
        let last = (self.held.iter().rev()).find(|held| held.line.author() == line.author());
        if last.is_some_and(|last| heard_at.saturating_sub(last.heard_at) < Self::TALK_INTERVAL) {
            return false;
        }
        if self.held.len() == Self::MOST {
            self.held.pop_front();
        }
        self.held.push_back(HeardLine { line, heard_at });
        true
    }

    /// The lines it holds, the oldest first.
    pub(crate) fn iter(&self) -> impl Iterator<Item = &LobbyLine> {
        self.held.iter().map(|held| &held.line)
    }
}

#[cfg(test)]
mod tests;
