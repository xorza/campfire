use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::lifecycle::RemovedComponents;
use bevy::ecs::query::Allow;
use bevy::ecs::system::{Commands, Query};
use campfire_sim::Unpredicted;
use campfire_units::{Disguise, Owner};
use campfire_values::{Relation, Team, UnitType};

use crate::own_player::OwnPlayer;
use crate::view::drawing::Drawing;
use crate::view::wearer::Wearer;

/// On a disguised unit: the type the client draws it as, its disguise's, and whose color it
/// wears, its disguise's to a player not friendly to its own team and its own to the rest, as
/// Zero Hour's `changeVisualDisguise` shows the truth to allies and observers
/// (04-capabilities/vision.md, A disguise is a look and a pass).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Guise {
    pub(crate) unit_type: UnitType,
    pub(crate) wearer: Wearer,
}

/// The disguised units, each with its team, its owner and the guise it wears.
type Disguised<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static Disguise,
        &'static Team,
        Option<&'static Owner>,
        Option<&'static Guise>,
    ),
    Allow<Unpredicted>,
>;

impl Guise {
    /// The guise of a unit that wears `own` of itself in `disguise`, to a client that regards its
    /// team as `relation`, none for a client that does not play.
    pub(crate) fn of(disguise: Disguise, own: Wearer, relation: Option<Relation>) -> Self {
        let wearer = match relation {
            Some(Relation::Friendly) | None => own,
            Some(Relation::Neutral | Relation::Hostile) => {
                Wearer::of(disguise.team, disguise.player_slot)
            }
        };
        Self {
            unit_type: disguise.unit_type,
            wearer,
        }
    }

    /// Gives each disguised unit its guise, and takes it from each whose disguise ended, its
    /// drawing taken down on each change, so the next draw draws it as it looks now.
    pub(crate) fn wear(
        own: OwnPlayer<'_, '_>,
        disguised: Disguised<'_, '_>,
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
        for (unit, &disguise, &team, owner, worn) in &disguised {
            let relation = own.relation_to(team).filter(|_| plays);
            let own = Wearer::of(team, owner.map(|owner| owner.player_slot()));
            let guise = Self::of(disguise, own, relation);
            if worn != Some(&guise) {
                commands.entity(unit).insert(guise);
                redraw(&mut commands, unit);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use campfire_common::PlayerSlot;

    use super::*;

    #[test]
    fn a_guise_wears_its_disguise_s_color_to_a_player_not_friendly_to_its_team() {
        let (team, player) = (
            |team| Wearer::Team(Team::new(team)),
            |player_slot| Wearer::Player(PlayerSlot::new(player_slot)),
        );
        let disguise = |player_slot: Option<u32>| Disguise {
            unit_type: UnitType::new(3),
            team: Team::new(2),
            player_slot: player_slot.map(PlayerSlot::new),
            reveal_range: None,
        };
        let seen = |disguise: Disguise| {
            [
                Some(Relation::Friendly),
                None,
                Some(Relation::Neutral),
                Some(Relation::Hostile),
            ]
            .map(|relation| Guise::of(disguise, player(1), relation).wearer)
        };
        // Of a unit of player 5, it wears that player's; of one no player owns, its team's.
        assert_eq!(
            seen(disguise(Some(5))),
            [player(1), player(1), player(5), player(5)]
        );
        assert_eq!(
            seen(disguise(None)),
            [player(1), player(1), team(2), team(2)]
        );
        assert_eq!(
            Guise::of(disguise(None), player(1), None).unit_type,
            UnitType::new(3)
        );
    }
}
