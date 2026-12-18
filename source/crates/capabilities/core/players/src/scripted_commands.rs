use bevy_ecs::resource::Resource;
use bevy_ecs::system::ResMut;
use bevy_ecs::world::World;
use campfire_common::PlayerSlot;
use campfire_sim::{Capability, SimResource, StableId};
use serde::{Deserialize, Serialize};

use crate::order_units::OrderUnits;

/// The orders the mode's scripts gave that the next Inputs stage takes, each a command of its
/// units' owner to one capability, after the players' own commands of the tick, in the order
/// given (04-capabilities/control.md, A mode orders units as their owner does): units and bodies
/// end to end, each command ending where the next starts. `MOST` commands and `MOST_UNITS` units
/// at the most. State, as an order a mode's timer gives waits from one tick to the next.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScriptedCommands {
    commands: Vec<CommandEnds>,
    units: Vec<StableId>,
    bodies: Vec<u8>,
}

/// A command of `ScriptedCommands` as it keeps one: its player, the capability it goes to, and
/// where its units and its body end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct CommandEnds {
    player_slot: PlayerSlot,
    capability: Capability,
    units_end: u32,
    body_end: u32,
}

/// A command `ScriptedCommands` holds, as `TickCommands` reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ScriptedCommand<'a> {
    pub(crate) player_slot: PlayerSlot,
    pub(crate) units: &'a [StableId],
    pub(crate) body: &'a [u8],
}

/// Why `ScriptedCommands` took no command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScriptedCommandsFull {
    Commands,
    Units,
}

impl ScriptedCommands {
    /// The most commands it holds: an Inputs stage reads each of them.
    pub const MOST: usize = 1024;

    /// The most units its commands name together.
    pub const MOST_UNITS: usize = 16_384;

    /// Takes the command of `player_slot` to `capability` of `body`, to `units`, which rise, after
    /// the others; an error, and no command, when it holds its most of either.
    pub fn push(
        &mut self,
        player_slot: PlayerSlot,
        capability: Capability,
        units: &[StableId],
        body: &[u8],
    ) -> Result<(), ScriptedCommandsFull> {
        assert!(OrderUnits::rises(units), "a command's units rise");
        if self.commands.len() >= Self::MOST {
            return Err(ScriptedCommandsFull::Commands);
        }
        if self.units.len() + units.len() > Self::MOST_UNITS {
            return Err(ScriptedCommandsFull::Units);
        }
        self.units.extend_from_slice(units);
        self.bodies.extend_from_slice(body);
        let end = |len: usize| u32::try_from(len).expect("a bound of `MOST_UNITS` fits u32");
        self.commands.push(CommandEnds {
            player_slot,
            capability,
            units_end: end(self.units.len()),
            body_end: u32::try_from(self.bodies.len()).expect("the bodies of `MOST` fit u32"),
        });
        Ok(())
    }

    pub const fn len(&self) -> usize {
        self.commands.len()
    }

    pub const fn is_empty(&self) -> bool {
        self.commands.is_empty()
    }

    /// The commands to `capability`, in the order given.
    pub(crate) fn of(&self, capability: Capability) -> impl Iterator<Item = ScriptedCommand<'_>> {
        let starts = self.commands.iter().scan((0, 0), |start, command| {
            let (units, body) = *start;
            *start = (command.units_end as usize, command.body_end as usize);
            Some((units, body, command))
        });
        starts
            .filter(move |(_, _, command)| command.capability == capability)
            .map(|(units, body, command)| ScriptedCommand {
                player_slot: command.player_slot,
                units: &self.units[units..command.units_end as usize],
                body: &self.bodies[body..command.body_end as usize],
            })
    }

    /// Empties it once Inputs closed, as every capability read its commands.
    pub(crate) fn clear(mut commands: ResMut<'_, Self>) {
        if !commands.is_empty() {
            commands.commands.clear();
            commands.units.clear();
            commands.bodies.clear();
        }
    }
}

impl SimResource for ScriptedCommands {
    const NAME: &'static str = "players.scripted_commands";

    // At most `MOST` commands of `MOST_UNITS` units, the ends of each rising to the lengths of
    // the units and the bodies, and each command's units rising.
    fn check(&self, _: &World) -> bool {
        if self.commands.len() > Self::MOST || self.units.len() > Self::MOST_UNITS {
            return false;
        }
        let (mut units, mut body) = (0, 0);
        for command in &self.commands {
            let (units_end, body_end) = (command.units_end as usize, command.body_end as usize);
            let held = self.units.get(units..units_end);
            if !held.is_some_and(OrderUnits::rises) || body_end < body {
                return false;
            }
            (units, body) = (units_end, body_end);
        }
        units == self.units.len() && body == self.bodies.len()
    }
}

#[cfg(test)]
mod tests {
    use bevy_ecs::world::World;
    use campfire_common::{PlayerSlot, StableNumber};
    use campfire_sim::{Capability, SimResource, StableId};

    use crate::scripted_commands::{ScriptedCommand, ScriptedCommands, ScriptedCommandsFull};

    fn ids(ids: &[u64]) -> Vec<StableId> {
        (ids.iter())
            .map(|&id| StableId::from(StableNumber::new(id)))
            .collect()
    }

    #[test]
    fn a_capability_reads_its_commands_in_order_and_a_full_queue_takes_none() {
        let (one, two) = (PlayerSlot::new(1), PlayerSlot::new(2));
        let mut commands = ScriptedCommands::default();
        commands
            .push(one, Capability::Orders, &ids(&[4, 9]), &[7, 7])
            .unwrap();
        commands
            .push(two, Capability::Production, &ids(&[5]), &[1])
            .unwrap();
        commands
            .push(two, Capability::Orders, &ids(&[6]), &[3])
            .unwrap();
        let orders = ids(&[4, 9, 6]);
        let read: Vec<ScriptedCommand<'_>> = commands.of(Capability::Orders).collect();
        assert_eq!(
            read,
            [
                ScriptedCommand {
                    player_slot: one,
                    units: &orders[..2],
                    body: &[7, 7],
                },
                ScriptedCommand {
                    player_slot: two,
                    units: &orders[2..],
                    body: &[3],
                },
            ]
        );
        assert_eq!(commands.of(Capability::Items).count(), 0);
        assert!(commands.check(&World::new()));

        let many = ids(&(0..16_382).collect::<Vec<_>>());
        assert_eq!(
            commands.push(one, Capability::Orders, &many, &[]),
            Err(ScriptedCommandsFull::Units),
        );
        assert_eq!(commands.len(), 3);
        let mut full = ScriptedCommands::default();
        for _ in 0..ScriptedCommands::MOST {
            full.push(one, Capability::Orders, &[], &[]).unwrap();
        }
        assert_eq!(
            full.push(one, Capability::Orders, &[], &[]),
            Err(ScriptedCommandsFull::Commands),
        );
    }

    #[test]
    fn a_restore_of_ends_past_the_lists_or_of_units_that_fall_is_refused() {
        let mut commands = ScriptedCommands::default();
        commands
            .push(PlayerSlot::new(0), Capability::Orders, &ids(&[2, 3]), &[1])
            .unwrap();
        let mut past = commands.clone();
        past.units.pop();
        assert!(!past.check(&World::new()));
        let mut falling = commands.clone();
        falling.units.reverse();
        assert!(!falling.check(&World::new()));
        let mut short = commands;
        short.bodies.push(0);
        assert!(!short.check(&World::new()));
    }
}
