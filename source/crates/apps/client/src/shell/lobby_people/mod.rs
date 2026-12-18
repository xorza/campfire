use campfire_common::PackageFingerprint;
use campfire_protocol::{LobbyPresence, MainKey, PlayerName};

/// The presences the lobby holds: of each player the newest of the lobby's mode, as a relay keeps
/// the newest of an addressable event, one of a player who left too, which takes the last one's
/// place until it expires; at most `MOST` players (05-protocol-spec.md, Presence is an addressable
/// event; 05-protocol-spec.md, A relay is trusted for nothing).
#[derive(Debug, Default)]
pub(crate) struct LobbyPeople {
    held: Vec<LobbyPresence>,
}

impl LobbyPeople {
    /// The most players it holds: a presence of another past them is dropped, so a relay that
    /// sends many costs the lobby no more (02-engine-core.md, One subscription reads the lobby).
    pub(crate) const MOST: usize = 256;

    /// Takes `presence` if it is of the lobby of `mode`, live at `now`, in Unix seconds, and
    /// newer than the one it holds of its player, in any order; whether it took it.
    pub(crate) fn take(
        &mut self,
        presence: LobbyPresence,
        mode: PackageFingerprint,
        now: u64,
    ) -> bool {
        if presence.fields().mode != mode || now >= presence.expires_at() {
            return false;
        }
        let author = *presence.author();
        match (self.held.iter()).position(|held| *held.author() == author) {
            Some(at) if presence.event().replaces(self.held[at].event()) => {
                self.held[at] = presence;
            }
            None if self.held.len() < Self::MOST => self.held.push(presence),
            Some(_) | None => return false,
        }
        true
    }

    /// Drops each presence that expired at `now`, in Unix seconds; whether one did.
    pub(crate) fn expire(&mut self, now: u64) -> bool {
        let held = self.held.len();
        self.held.retain(|presence| now < presence.expires_at());
        self.held.len() != held
    }

    /// The presences of the players in the lobby at `now`, in Unix seconds, in no order.
    pub(crate) fn here(&self, now: u64) -> impl Iterator<Item = &LobbyPresence> {
        (self.held.iter()).filter(move |presence| presence.here(now))
    }

    /// The name `author` shows as: the one of their presence it holds, here or gone, or their
    /// key's.
    pub(crate) fn name_of(&self, author: &MainKey) -> PlayerName {
        let held = self
            .held
            .iter()
            .find(|presence| presence.author() == author);
        let named = held.and_then(|presence| presence.fields().name.clone());
        named.unwrap_or_else(|| PlayerName::of_key(author))
    }
}

#[cfg(test)]
mod tests;
