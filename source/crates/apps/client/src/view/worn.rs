use bevy::ecs::query::{Changed, Or, QueryData};
use campfire_units::Owner;
use campfire_values::{Team, UnitType};

use crate::view::guise::Guise;
use crate::view::wearer::Wearer;

/// What a unit's color is of: its team, its player, and the guise it wears in their place.
#[derive(QueryData, Debug)]
pub(crate) struct Worn {
    team: &'static Team,
    owner: Option<&'static Owner>,
    guise: Option<&'static Guise>,
}

/// A unit whose `Worn` may have changed, as a change of its owner moves it to another player.
pub(crate) type ChangedWorn = Or<(Changed<Team>, Changed<Owner>)>;

impl WornItem<'_, '_> {
    /// The type the unit, of `own`, is drawn as: its guise's while it wears one.
    pub(crate) fn type_drawn(&self, own: UnitType) -> UnitType {
        self.guise.map_or(own, |guise| guise.unit_type)
    }

    /// Whose color the unit wears.
    pub(crate) fn wearer(&self) -> Wearer {
        self.guise.map_or_else(
            || Wearer::of(*self.team, self.owner.map(|owner| owner.player_slot())),
            |guise| guise.wearer,
        )
    }
}
