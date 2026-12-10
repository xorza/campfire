use std::fmt;

use bevy_ecs::entity::Entity;
use bevy_ecs::query::{Allow, With, Without};
use bevy_ecs::system::{Query, Res, SystemParam, SystemState};
use bevy_ecs::world::World;
use campfire_common::PlayerSlot;
use campfire_sim::{EntityIndex, StableId, Unpredicted};
use campfire_values::UnitType;

use crate::kind::avatar::Avatar;
use crate::kind::dead::Dead;
use crate::kind::owner::Owner;

/// Who a player commands, the one rule the server's bots, a client and its view read: a player's
/// avatar, in a mode with avatars, is the unit its slot owns of a type the book tags `avatar`,
/// alive or dead, whichever capabilities the mode declares and however many units the player
/// owns, as its type marks it an `Avatar`; and its living units of a type, which a bot's order
/// may name. A world with no match, and so no tag book, has no avatar.
#[derive(SystemParam)]
pub struct PlayerUnits<'w, 's> {
    index: Res<'w, EntityIndex>,
    avatars: Query<'w, 's, AvatarData, AvatarFilter>,
    living: Query<'w, 's, LivingData, LivingFilter>,
}

/// What a lookup of units by type reads of each: its stable id, its owner and its type.
pub(crate) type LivingData = (&'static StableId, &'static Owner, &'static UnitType);

/// The units a lookup by type visits: the living, the ones the client only receives too.
pub(crate) type LivingFilter = (Without<Dead>, Allow<Unpredicted>);

/// What a lookup of an avatar reads of each: its entity, its stable id and its owner.
pub(crate) type AvatarData = (Entity, &'static StableId, &'static Owner);

/// The units a lookup of an avatar visits: the avatars, the ones the client only receives too.
pub(crate) type AvatarFilter = (With<Avatar>, Allow<Unpredicted>);

/// `PlayerUnits` for code that holds the world itself, as an exclusive system does, its query
/// kept between reads.
pub struct HeldPlayerUnits(SystemState<PlayerUnits<'static, 'static>>);

/// A unit a player commands: its entity and its stable id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Commanded {
    pub entity: Entity,
    pub id: StableId,
}

impl PlayerUnits<'_, '_> {
    /// The avatar of `player_slot`; the lowest stable id should it own several, none before it
    /// spawns or in a mode with no avatars.
    pub fn avatar(&self, player_slot: PlayerSlot) -> Option<Commanded> {
        Commanded::avatar_among(self.avatars.iter(), player_slot)
    }

    /// Puts into `out`, cleared first, the living units `player_slot` owns of `unit_type`, by
    /// stable id, rising.
    pub fn typed(&self, player_slot: PlayerSlot, unit_type: UnitType, out: &mut Vec<StableId>) {
        out.clear();
        out.extend(
            self.living
                .iter()
                .filter(|&(_, owner, &typed)| {
                    owner.player_slot() == player_slot && typed == unit_type
                })
                .map(|(&id, ..)| id),
        );
        out.sort_unstable();
    }

    /// Puts into `out`, cleared first, the living units `player_slot` owns, by stable id, rising.
    pub fn owned(&self, player_slot: PlayerSlot, out: &mut Vec<StableId>) {
        out.clear();
        out.extend(
            self.living
                .iter()
                .filter(|&(_, owner, _)| owner.player_slot() == player_slot)
                .map(|(&id, ..)| id),
        );
        out.sort_unstable();
    }

    /// Puts into `out`, cleared first, the living units of `ids`, rising, that `player_slot` owns,
    /// each once, by stable id, rising: of a bot's think, the units it names that are its own. It
    /// looks each id up, so it costs by the ids it is given, not by the units of the match.
    pub fn listed(&self, player_slot: PlayerSlot, ids: &[StableId], out: &mut Vec<StableId>) {
        debug_assert!(ids.is_sorted(), "the listed ids rise");
        out.clear();
        out.extend(ids.iter().copied().filter(|&id| {
            let unit = self
                .index
                .get(id)
                .and_then(|entity| self.living.get(entity).ok());
            unit.is_some_and(|(_, owner, _)| owner.player_slot() == player_slot)
        }));
        out.dedup();
    }
}

impl Commanded {
    /// The avatar of `player_slot` among `avatars`: the lowest stable id should it own several.
    pub(crate) fn avatar_among<'a>(
        avatars: impl Iterator<Item = (Entity, &'a StableId, &'a Owner)>,
        player_slot: PlayerSlot,
    ) -> Option<Self> {
        avatars
            .filter(|&(_, _, owner)| owner.player_slot() == player_slot)
            .map(|(entity, &id, _)| Self { entity, id })
            .min_by_key(|unit| unit.id)
    }
}

impl HeldPlayerUnits {
    /// The param, of `world`, the world it was made of.
    pub fn get<'w, 's>(&'s mut self, world: &'w World) -> PlayerUnits<'w, 's> {
        self.0.get(world).expect("its params are always valid")
    }

    pub fn new(world: &mut World) -> Self {
        Self(SystemState::new(world))
    }
}

/// Its state holds the world's ids of what it reads, which print nothing of use.
impl fmt::Debug for HeldPlayerUnits {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("HeldPlayerUnits")
    }
}

/// A system param holds borrows of the world, whose queries print nothing of use.
impl fmt::Debug for PlayerUnits<'_, '_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PlayerUnits")
    }
}

#[cfg(test)]
mod tests {
    use bevy_ecs::system::RunSystemOnce;
    use campfire_sim::IdAllocator;

    use super::*;

    #[test]
    fn the_listed_units_are_the_living_ones_of_the_ids_their_player_owns_each_once() {
        // Four units by rising id: the first and the last of player 0, the second of player 1,
        // the third of player 0 and dead; and an id of no unit, past them.
        let mut world = World::new();
        world.init_resource::<EntityIndex>();
        let mut ids = IdAllocator::default();
        let [a, b, c, d, none] = [(); 5].map(|()| ids.allocate());
        let unit_type = UnitType::new(0);
        let [own, other] = [0, 1].map(|slot| Owner::new(PlayerSlot::new(slot)));
        world.spawn((a, own, unit_type));
        world.spawn((b, other, unit_type));
        world.spawn((c, own, unit_type, Dead));
        world.spawn((d, own, unit_type));
        let listed = |world: &mut World, slot, ids: Vec<StableId>| {
            let read = move |units: PlayerUnits<'_, '_>| {
                // What the buffer held is cleared.
                let mut out = vec![none];
                units.listed(PlayerSlot::new(slot), &ids, &mut out);
                out
            };
            world.run_system_once(read).unwrap()
        };
        assert_eq!(listed(&mut world, 0, vec![a, b, c, d, d, none]), [a, d]);
        assert_eq!(listed(&mut world, 1, vec![a, b, c, d, d, none]), [b]);
        assert_eq!(listed(&mut world, 0, vec![b, c, none]), []);
        assert_eq!(listed(&mut world, 0, vec![]), []);
    }
}
