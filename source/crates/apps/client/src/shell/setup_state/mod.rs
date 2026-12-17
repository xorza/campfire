use std::ffi::OsString;
use std::mem;

use bevy::ecs::resource::Resource;
use campfire_client_files::{OptionValues, SetupMenuFields};
use campfire_common::{DeclaredName, MapName};
use campfire_mode::OptionData;
use campfire_values::Scalar;

use crate::command_line::ShellArgs;
use crate::shell::pick_holders::PickHolders;

/// What the player set up of a match, by the rows of the mode's setup: the place of its map among
/// the setup's, each player slot, the first the player's own, and the row of each option, or
/// whether its check box is checked, 0 or 1.
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub(crate) struct SetupState {
    pub(crate) map: usize,
    pub(crate) slots: Vec<SlotState>,
    pub(crate) options: Vec<usize>,
}

/// What a player slot takes: its player's row; the value of each of its picks, by its place among
/// the pick's values, and the row of its team, none unpicked; and the start it picked, none
/// unpicked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SlotState {
    pub(crate) player: usize,
    pub(crate) picks: Vec<Option<usize>>,
    pub(crate) team: Option<usize>,
    pub(crate) start: Option<usize>,
}

impl SetupState {
    /// The setup as the shell opens it: the first map, the first bot against the player, every
    /// other slot empty, and each option at its default of `defaults`, its first row when no row
    /// gives that.
    pub(crate) fn new(setup: &SetupMenuFields, defaults: &[Scalar]) -> Self {
        let slot = SlotState {
            player: 0,
            picks: vec![None; setup.picks.len()],
            team: None,
            start: None,
        };
        let mut slots = vec![slot; setup.slots.len()];
        let bot = setup.players.iter().position(|player| player.bot.is_some());
        if let (Some(slot), Some(bot)) = (slots.get_mut(1), bot) {
            slot.player = bot;
        }
        let options = (setup.options.iter().zip(defaults))
            .map(|(option, &default)| match &option.values {
                OptionValues::Rows(rows) => (rows.iter())
                    .position(|row| row.value == default)
                    .unwrap_or(0),
                OptionValues::Check { checked, .. } => usize::from(*checked == default),
            })
            .collect();
        Self {
            map: 0,
            slots,
            options,
        }
    }

    /// The value a session of no pick takes of `option`.
    pub(crate) fn default_of(option: &OptionData) -> Scalar {
        (option.value(option.default_place())).expect("an option's default is one of its values")
    }

    /// Whether a player holds the slot at `slot`: the player's own, or one of a bot.
    pub(crate) fn holds(&self, setup: &SetupMenuFields, slot: usize) -> bool {
        slot == 0 || self.bot(setup, slot).is_some()
    }

    fn bot<'a>(&self, setup: &'a SetupMenuFields, slot: usize) -> Option<&'a DeclaredName> {
        setup.players[self.slots[slot].player].bot.as_ref()
    }

    /// How many players the match starts with.
    pub(crate) fn players(&self, setup: &SetupMenuFields) -> usize {
        (0..self.slots.len())
            .filter(|&slot| self.holds(setup, slot))
            .count()
    }

    /// Gives the slot at `slot` the player of the row `row`; one left empty leaves its picks and
    /// its start, so another slot may take them.
    pub(crate) fn set_player(&mut self, setup: &SetupMenuFields, slot: usize, row: usize) {
        self.slots[slot].player = row;
        if !self.holds(setup, slot) {
            let state = &mut self.slots[slot];
            state.start = None;
            state.picks.fill(None);
        }
    }

    /// The values of the pick at `pick` of `setup` the slot at `slot` may take, by their places,
    /// in their order: each but, of a pick one slot holds a value of, `holders`, those another
    /// slot holds.
    pub(crate) fn offered<'a>(
        &'a self,
        setup: &SetupMenuFields,
        holders: PickHolders,
        slot: usize,
        pick: usize,
    ) -> impl Iterator<Item = usize> + 'a {
        let held = move |value: usize| {
            (self.slots.iter().enumerate())
                .any(|(at, other)| at != slot && other.picks[pick] == Some(value))
        };
        (0..setup.picks[pick].values.len())
            .filter(move |&value| holders == PickHolders::Many || !held(value))
    }

    /// Takes the map at `map`, where no slot has picked a start yet.
    pub(crate) fn set_map(&mut self, map: usize) {
        if mem::replace(&mut self.map, map) != map {
            for slot in &mut self.slots {
                slot.start = None;
            }
        }
    }

    /// The slot that picked the start at `start`.
    pub(crate) fn holder(&self, start: usize) -> Option<usize> {
        (self.slots.iter()).position(|slot| slot.start == Some(start))
    }

    /// Gives the start at `start` to the next player, as a click on it: a free one to the first
    /// player of none, or the player's own slot when each has one; a picked one to the next
    /// player after its own, or to none past the last.
    pub(crate) fn pass_start(&mut self, setup: &SetupMenuFields, start: usize) {
        let held = |slot: &usize| self.holds(setup, *slot);
        let next = if let Some(holder) = self.holder(start) {
            (holder + 1..self.slots.len()).find(held)
        } else {
            let mut players = (0..self.slots.len()).filter(held);
            (players.find(|&slot| self.slots[slot].start.is_none())).or(Some(0))
        };
        self.free_start(start);
        if let Some(slot) = next {
            self.slots[slot].start = Some(start);
        }
    }

    /// Frees the start at `start`.
    pub(crate) fn free_start(&mut self, start: usize) {
        if let Some(holder) = self.holder(start) {
            self.slots[holder].start = None;
        }
    }

    /// The arguments of the command line that plays this setup on the map `map`, of the mode and
    /// in the data directory of `shell`: the slots no player holds stay open, and what the setup
    /// leaves unpicked is not named (02-engine-core.md, A session starts by its command line).
    pub(crate) fn command_line(
        &self,
        setup: &SetupMenuFields,
        map: &MapName,
        shell: &ShellArgs,
    ) -> Vec<OsString> {
        let mut line: Vec<OsString> = vec!["local".into(), "--data".into()];
        line.push(shell.data.clone().into());
        let mut arg = |name: &str, value: String| line.extend([name.into(), value.into()]);
        arg("--map", map.to_string());
        for (at, slot) in self.slots.iter().enumerate() {
            if let Some(bot) = self.bot(setup, at)
                && at > 0
            {
                arg("--server-bot", format!("{at}={bot}"));
            }
            if !self.holds(setup, at) {
                continue;
            }
            for (pick, &held) in setup.picks.iter().zip(&slot.picks) {
                if let Some(held) = held {
                    let (choice, value) = (&pick.choice, &pick.values[held].name);
                    arg("--pick", format!("{at}:{choice}={value}"));
                }
            }
            if let Some(start) = slot.start {
                let (choice, value) = (&setup.map.choice, &setup.map.values[start]);
                arg("--pick", format!("{at}:{choice}={value}"));
            }
            if let Some(team) = slot.team {
                arg("--team", format!("{at}={}", setup.teams.teams[team].name));
            }
        }
        for (option, &picked) in setup.options.iter().zip(&self.options) {
            let value = match &option.values {
                OptionValues::Rows(rows) => rows[picked].value,
                OptionValues::Check { unchecked, checked } => [*unchecked, *checked][picked],
            };
            arg("--option", format!("{}={value}", option.option));
        }
        line.push(shell.mode.clone().into());
        line
    }
}

#[cfg(test)]
mod tests;
