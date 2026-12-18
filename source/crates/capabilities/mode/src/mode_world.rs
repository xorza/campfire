use bevy_ecs::world::World;
use campfire_common::{PlayerSlot, Tick};
use campfire_script::StateValue;
use campfire_sim::SimTick;
use campfire_units::UnitsWorld;
use campfire_values::Team;

use crate::match_end::{MatchEnd, MatchResult};
use crate::match_mode::MatchMode;
use crate::match_picks::MatchPicks;
use crate::match_tallies::MatchTallies;
use crate::mode_state::{ModeAudience, ModeState};
use crate::save_asked::SaveAsked;

/// What the mode module gives a world, for every crate.
pub trait ModeWorld {
    /// The end of the match, once it ended.
    fn match_end(&self) -> Option<MatchEnd>;

    /// The boundary the match's mode last asked for a save at, by `ctx.save()`, by the tick
    /// it comes before.
    fn save_asked(&self) -> Option<Tick>;

    /// The team of player `player_slot` in the match; `None` before the mode installs, or for
    /// a player slot the session does not have.
    fn team_of(&self, player_slot: PlayerSlot) -> Option<Team>;
}

impl ModeWorld for World {
    fn match_end(&self) -> Option<MatchEnd> {
        self.get(self.match_entity()?).copied()
    }

    fn save_asked(&self) -> Option<Tick> {
        self.get_resource::<SaveAsked>().map(|asked| asked.at())
    }

    fn team_of(&self, player_slot: PlayerSlot) -> Option<Team> {
        self.get_resource::<MatchMode>()?.team_of(player_slot)
    }
}

/// What the mode module gives a world, for its own crate.
pub(crate) trait ModeWorldCrate {
    /// The fields of the mode's state class of audience `S`, on the match's entity, which every
    /// match with a mode spawns with them.
    fn mode_fields<S: ModeAudience>(&self) -> &[StateValue];

    /// Writes `values`, the fields of the class of audience `S` as a call left them, unless they
    /// are what the match holds, so a call that changed none marks nothing changed.
    fn commit_mode_fields<S: ModeAudience>(&mut self, values: &[StateValue]);

    /// Writes `picks`, what the players hold as a call left it, unless they are what the match
    /// shows.
    fn commit_picks(&mut self, picks: MatchPicks);

    /// Ends the match in the tick that runs with `result`: the one way a match ends, which puts
    /// the end and every player's tallies on the match's entity together (04-capabilities/games.md, One
    /// end writes both).
    fn end_match(&mut self, result: MatchResult);
}

impl ModeWorldCrate for World {
    fn mode_fields<S: ModeAudience>(&self) -> &[StateValue] {
        let entity = self
            .match_entity()
            .expect("a match that started has its entity");
        let state = self.get::<ModeState<S>>(entity);
        state
            .expect("the match's entity holds the mode's state")
            .values()
    }

    fn commit_mode_fields<S: ModeAudience>(&mut self, values: &[StateValue]) {
        let entity = self
            .match_entity()
            .expect("a match that started has its entity");
        let mut state = self
            .get_mut::<ModeState<S>>(entity)
            .expect("the match's entity holds the mode's state");
        if state.values() != values {
            state.values_mut().clone_from_slice(values);
        }
    }

    fn commit_picks(&mut self, picks: MatchPicks) {
        let entity = self
            .match_entity()
            .expect("a match that started has its entity");
        let mut held = self
            .get_mut::<MatchPicks>(entity)
            .expect("the match's entity holds its players' picks");
        if *held != picks {
            *held = picks;
        }
    }

    fn end_match(&mut self, result: MatchResult) {
        let tick = self.resource::<SimTick>().start();
        let entity = self
            .match_entity()
            .expect("a match that runs has its entity");
        let tallies = MatchTallies::of(self);
        let mut ended = self.entity_mut(entity);
        if let Some(tallies) = tallies {
            ended.insert(tallies);
        }
        ended.insert(MatchEnd::new(tick, result));
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use bevy_ecs::world::World;
    use campfire_script::StateValue;
    use campfire_sim::StableId;
    use campfire_units::{AudienceAll, AudienceNone};

    use crate::map_unit::MapUnit;
    use crate::match_mode::MatchMode;
    use crate::mode_world::ModeWorldCrate;

    /// What the mode module gives a world, for the tests and benches of any crate.
    pub trait ModeWorldInternals {
        /// The mode's state in the match, every field in the order of their names, as a
        /// mode call reads it.
        fn mode_state(&self) -> Vec<StateValue>;

        /// The id of the last unit the map places of the name `name`, as the map's scripts call
        /// it; `None` for a name no placed unit holds.
        fn map_unit_named(&self, name: &str) -> Option<StableId>;
    }

    impl ModeWorldInternals for World {
        fn mode_state(&self) -> Vec<StateValue> {
            let mut state = Vec::new();
            let (none, all) = (
                self.mode_fields::<AudienceNone>(),
                self.mode_fields::<AudienceAll>(),
            );
            self.resource::<MatchMode>()
                .schema
                .merge_state(none, all, &mut state);
            state
        }

        fn map_unit_named(&self, name: &str) -> Option<StableId> {
            let mode = self.resource::<MatchMode>();
            let placed = (0..).zip(&mode.placed);
            let (place, _) = placed
                .filter(|(_, unit)| unit.name.as_deref() == Some(name))
                .last()?;
            Some(MapUnit::id_of(mode.first, place))
        }
    }
}
