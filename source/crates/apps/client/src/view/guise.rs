use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::lifecycle::RemovedComponents;
use bevy::ecs::query::Allow;
use bevy::ecs::system::{Commands, Query};
use campfire_sim::Unpredicted;
use campfire_units::Disguise;
use campfire_values::{Relation, Team, UnitType};

use crate::own_player::OwnPlayer;
use crate::view::drawing::Drawing;

/// On a disguised unit: the type the client draws it as, its disguise's, and the team whose color
/// it wears, its disguise's to a player not friendly to its own team and its own to the rest, as
/// Zero Hour's `changeVisualDisguise` shows the truth to allies and observers
/// (04-capabilities/vision.md, A disguise is a look and a pass).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Guise {
    pub(crate) unit_type: UnitType,
    pub(crate) team: Team,
}

impl Guise {
    /// The guise of a unit of `team` in `disguise`, to a client that regards `team` as
    /// `relation`, none for a client that does not play.
    pub(crate) const fn of(disguise: Disguise, team: Team, relation: Option<Relation>) -> Self {
        let team = match relation {
            Some(Relation::Friendly) | None => team,
            Some(Relation::Neutral | Relation::Hostile) => disguise.team,
        };
        Self {
            unit_type: disguise.unit_type,
            team,
        }
    }

    /// The team whose color a unit of `team` and `guise` wears.
    pub(crate) fn team((team, guise): (&Team, Option<&Self>)) -> Team {
        guise.map_or(*team, |guise| guise.team)
    }

    /// Gives each disguised unit its guise, and takes it from each whose disguise ended, its
    /// drawing taken down on each change, so the next draw draws it as it looks now.
    pub(crate) fn wear(
        own: OwnPlayer<'_, '_>,
        disguised: Query<'_, '_, (Entity, &Disguise, &Team, Option<&Self>), Allow<Unpredicted>>,
        mut ended: RemovedComponents<'_, '_, Disguise>,
        drawings: Query<'_, '_, &Drawing, Allow<Unpredicted>>,
        mut commands: Commands<'_, '_>,
    ) {
        let redraw = |commands: &mut Commands<'_, '_>, unit| {
            if let Ok(drawing) = drawings.get(unit) {
                commands.entity(drawing.root()).despawn();
            }
        };
        for unit in ended.read() {
            if disguised.contains(unit) {
                continue;
            }
            if let Ok(mut entity) = commands.get_entity(unit) {
                entity.try_remove::<Self>();
            }
            redraw(&mut commands, unit);
        }
        let plays = own.player_slot().is_some();
        for (unit, &disguise, &team, worn) in &disguised {
            let relation = own.relation_to(team).filter(|_| plays);
            let guise = Self::of(disguise, team, relation);
            if worn != Some(&guise) {
                commands.entity(unit).insert(guise);
                redraw(&mut commands, unit);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_guise_wears_its_disguise_s_color_to_a_player_not_friendly_to_its_team() {
        let disguise = Disguise {
            unit_type: UnitType::new(3),
            team: Team::new(2),
            reveal_range: None,
        };
        let worn = |relation| Guise::of(disguise, Team::new(1), relation).team;
        let seen = [
            Some(Relation::Friendly),
            None,
            Some(Relation::Neutral),
            Some(Relation::Hostile),
        ]
        .map(worn);
        assert_eq!(seen, [1, 1, 2, 2].map(Team::new));
        assert_eq!(
            Guise::of(disguise, Team::new(1), None).unit_type,
            UnitType::new(3)
        );
    }
}
