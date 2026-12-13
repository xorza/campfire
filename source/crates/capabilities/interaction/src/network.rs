use bevy_ecs::entity::Entity;
use bevy_ecs::query::{With, Without};
use bevy_ecs::world::World;
use campfire_common::PlayerSlot;
use campfire_declarations::ById;
use campfire_sim::StableId;
use campfire_units::{Dead, Owner};
use campfire_values::UnitType;

use crate::enter_spec::EnterSpec;
use crate::riders::Riders;

/// The containers of one player's network, its living containers of an `enter` of `network`, by
/// stable id, rising, as Zero Hour's `TunnelTracker` holds a player's tunnels: their riders are
/// the network's, each in the container it entered (04-capabilities/interaction.md, A container may
/// share its riders with its player's others). Scratch: its holder gathers it again for each read.
#[derive(Debug, Default)]
pub struct Network {
    members: Vec<NetworkMember>,
}

/// A container of a network, by its stable id, which orders the network, and its entity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct NetworkMember {
    id: StableId,
    entity: Entity,
}

impl Network {
    /// Gathers, cleared first, the units of `units` that `player` owns, of a type whose `enter`
    /// of `specs` is a network's.
    pub fn gather<'a>(
        &mut self,
        units: impl IntoIterator<Item = (Entity, &'a StableId, &'a Owner, &'a UnitType)>,
        specs: &ById<UnitType, EnterSpec>,
        player: PlayerSlot,
    ) {
        self.members.clear();
        self.members.extend(
            units
                .into_iter()
                .filter(|&(_, _, owner, &unit_type)| {
                    owner.player_slot() == player
                        && specs.get(unit_type).is_some_and(|spec| spec.network)
                })
                .map(|(entity, &id, ..)| NetworkMember { id, entity }),
        );
        self.members.sort_unstable();
    }

    /// Gathers the network of `player` of the living containers of `world`.
    pub(crate) fn gather_world(&mut self, world: &World, player: PlayerSlot) {
        let units = world
            .try_query_filtered::<(Entity, &StableId, &Owner, &UnitType), (With<Riders>, Without<Dead>)>();
        let Some(mut units) = units else {
            self.members.clear();
            return;
        };
        let specs = world.resource::<ById<UnitType, EnterSpec>>();
        self.gather(units.iter(world), specs, player);
    }

    /// Its containers, by stable id, rising.
    pub fn entities(&self) -> impl ExactSizeIterator<Item = Entity> + '_ {
        self.members.iter().map(|member| member.entity)
    }

    /// Its first container but those of `but`: the one a fallen container's riders pass to.
    pub(crate) fn first_but(&self, but: &[Entity]) -> Option<Entity> {
        self.entities().find(|entity| !but.contains(entity))
    }

    /// The room the riders of its containers of `world` take together.
    pub(crate) fn room(&self, world: &World) -> u64 {
        self.entities()
            .filter_map(|entity| world.get::<Riders>(entity))
            .map(Riders::room)
            .sum()
    }
}
