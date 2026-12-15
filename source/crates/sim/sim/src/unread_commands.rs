use std::slice;

use bevy_ecs::resource::Resource;
use campfire_common::PlayerSlot;
use campfire_vitals::{Counter, SampleWindow};
use serde::{Deserialize, Serialize};

use crate::command::Addressee;
use crate::tick_inputs::TickInputs;

/// The commands of the last tick that nothing read: a payload that is no list of commands, a body
/// its addressee cannot decode, and a command to an addressee no module of the match reads. A
/// client may send any bytes, so a server plays on; a build of `internals` fails at the next tick's
/// start on any nothing took, whatever drives the match, so a sender whose encoder its decoder
/// disagrees with shows in every test (02-engine-core.md, A command nothing reads is counted). Not
/// state: the tick's start empties it. It counts every tick's too, by cause, which its start keeps,
/// so a server that plays on past them shows them (02-engine-core.md, The tick's reports are
/// counted).
#[derive(Resource, Debug, Default)]
pub struct UnreadCommands {
    entries: Vec<UnreadCommand>,
    flawed: Counter,
    undecodable: Counter,
    unaddressed: Counter,
}

/// The commands nothing read in a window, by cause.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnreadCounts {
    pub flawed: u64,
    pub undecodable: u64,
    pub unaddressed: u64,
}

/// A command of a player's that nothing read, by why.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnreadCommand {
    pub player_slot: PlayerSlot,
    pub cause: UnreadCause,
}

/// Why nothing read a command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnreadCause {
    /// Its payload is no list of commands, so none of its commands reaches an addressee.
    Flawed,
    /// Its addressee cannot decode its body.
    Undecodable(Addressee),
    /// No module of the match reads its addressee.
    Unaddressed(Addressee),
}

impl UnreadCommands {
    /// Starts the tick of `inputs` afresh: each payload with a flaw unread.
    pub fn begin(&mut self, inputs: &TickInputs) {
        #[cfg(feature = "internals")]
        assert!(
            self.entries.is_empty(),
            "commands nothing read in the last tick: {:?}; a test that sends them takes them",
            self.entries
        );
        self.entries.clear();
        for &player_slot in inputs.flawed() {
            self.push(player_slot, UnreadCause::Flawed);
        }
    }

    /// Keeps a command of `player_slot`'s that nothing read, for `cause`.
    pub fn push(&mut self, player_slot: PlayerSlot, cause: UnreadCause) {
        self.entries.push(UnreadCommand { player_slot, cause });
        match cause {
            UnreadCause::Flawed => self.flawed.add(1),
            UnreadCause::Undecodable(_) => self.undecodable.add(1),
            UnreadCause::Unaddressed(_) => self.unaddressed.add(1),
        }
    }

    /// The commands nothing read since the last take of `window`.
    pub const fn take_counts(&mut self, window: SampleWindow) -> UnreadCounts {
        UnreadCounts {
            flawed: self.flawed.take(window),
            undecodable: self.undecodable.take(window),
            unaddressed: self.unaddressed.take(window),
        }
    }

    pub const fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn iter(&self) -> slice::Iter<'_, UnreadCommand> {
        self.entries.iter()
    }
}

impl<'a> IntoIterator for &'a UnreadCommands {
    type Item = &'a UnreadCommand;
    type IntoIter = slice::Iter<'a, UnreadCommand>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use std::{mem, thread};

    use bevy_ecs::world::World;

    use crate::unread_commands::{UnreadCommand, UnreadCommands};

    impl UnreadCommands {
        /// Takes the commands of the last tick of `world` that nothing read.
        pub fn take(world: &mut World) -> Vec<UnreadCommand> {
            world
                .get_resource_mut::<Self>()
                .map_or_else(Vec::new, |mut unread| mem::take(&mut unread.entries))
        }
    }

    /// A match dropped after a tick whose commands nothing read, and nothing took, fails its
    /// test, as its next tick's start would.
    impl Drop for UnreadCommands {
        fn drop(&mut self) {
            assert!(
                self.entries.is_empty() || thread::panicking(),
                "commands nothing read in the last tick: {:?}; a test that sends them takes them",
                self.entries
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use campfire_common::PlayerSlot;
    use campfire_vitals::SampleWindow;

    use crate::command::Addressee;
    use crate::tick_inputs::{TickInput, TickInputs};
    use crate::unread_commands::{UnreadCause, UnreadCommands, UnreadCounts};

    #[test]
    #[should_panic(expected = "commands nothing read in the last tick")]
    fn a_tick_that_begins_over_a_command_nothing_took_fails_the_test() {
        let mut unread = UnreadCommands::default();
        unread.push(PlayerSlot::new(0), UnreadCause::Flawed);
        unread.begin(&TickInputs::default());
    }

    #[test]
    fn a_take_counts_every_tick_s_unread_commands_by_cause() {
        let mut unread = UnreadCommands::default();
        let slot = PlayerSlot::new(1);
        unread.push(slot, UnreadCause::Undecodable(Addressee::Players));
        unread.push(slot, UnreadCause::Undecodable(Addressee::Players));
        unread.push(slot, UnreadCause::Unaddressed(Addressee::Players));
        unread.entries.clear();
        // The next tick's start counts its flawed payload, and keeps the counts of the last.
        let mut inputs = TickInputs::default();
        inputs.push(TickInput {
            player_slot: slot,
            payload: &[0xff],
        });
        assert_eq!(inputs.flawed(), [slot]);
        unread.begin(&inputs);
        let counts = UnreadCounts {
            flawed: 1,
            undecodable: 2,
            unaddressed: 1,
        };
        assert_eq!(unread.take_counts(SampleWindow::Second), counts);
        assert_eq!(
            unread.take_counts(SampleWindow::Second),
            UnreadCounts::default()
        );
        assert_eq!(unread.take_counts(SampleWindow::Period), counts);
        unread.entries.clear();
    }
}
