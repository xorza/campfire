use bevy_ecs::query::Allow;
use bevy_ecs::system::{Query, SystemParam};
use campfire_geometry::Grid;
use campfire_players::PersonPlayers;
use campfire_sim::Unpredicted;
use campfire_units::{Owner, PlayArea};

use crate::route_planner::held_area::HeldArea;

/// What tells the area a walker's routes are held to: the match's play area, and who plays each
/// player (04-capabilities/navigation.md, A person's routes stay in the play area).
#[derive(SystemParam, Debug)]
pub(crate) struct HeldAreas<'w, 's> {
    areas: Query<'w, 's, &'static PlayArea, Allow<Unpredicted>>,
    persons: PersonPlayers<'w, 's>,
}

impl HeldAreas<'_, '_> {
    /// The play area of `grid` that a walker of `owner` is held to: one a person plays is, and
    /// another roams past it, as Zero Hour's computer "gets to cheat"; none in a match of no
    /// play area.
    pub(crate) fn of(&self, grid: &Grid, owner: Option<&Owner>) -> Option<HeldArea> {
        let area = self.areas.single().ok()?;
        self.persons
            .play(owner)
            .then(|| HeldArea::of(grid, area.bounds()))
    }
}
