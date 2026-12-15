use bevy_ecs::entity::Entity;
use bevy_ecs::world::{EntityRef, World};
use campfire_actions::{ListedAt, ListedSpec};
use campfire_declarations::ById;
use campfire_math::Vec3;
use campfire_script::{CallError, Frame, View};
use campfire_sim::{Position, StableId};
use campfire_units::{Dead, Destination, FlightGoal, Life, Owner, TimedDeath, UnitsWorld};
use campfire_values::{Share, TagSet, Team, UnitTags, UnitType};

use crate::Interaction;
use crate::boarding::Boarding;
use crate::containers::{ContainerFrame, Containers};
use crate::enter_spec::EnterSpec;
use crate::interaction_effect::InteractionEffect;
use crate::network::Network;
use crate::rider_size::RiderSize;
use crate::riders::{HeldFrom, Riders};
use crate::riding::{RiderParts, Riding};

/// The effect the `enter` kind ends its `on_resolve` with, which no data writes: its rider enters
/// the container it reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct EntryResolve;

impl ListedSpec for EntryResolve {
    fn queue(&self, at: ListedAt, frame: &mut Frame, _: &View) -> Result<(), CallError> {
        frame.queue(InteractionEffect::Enter {
            container: at.unit(),
        });
        Ok(())
    }
}

impl Riders {
    /// Puts the rider of `rider` in the container of `container`, when the container takes it;
    /// whether it did. A container takes a living rider of a size, not inside already, that its
    /// filter selects and its room fits, while it lives above its `full` share of life
    /// (04-capabilities/interaction.md, A container says who rides), a hurt one alone of a
    /// container that heals (04-capabilities/interaction.md, A container may heal its riders
    /// whole), of the rider's player, or of a free building no other player's rider holds
    /// (04-capabilities/interaction.md, A rider may enter its own player's container, or a free
    /// one). The rider leaves the world with its stable id and parts, its team alone sees it, and
    /// it walks nowhere; the container holds the `holding` tag, and a free building takes its first
    /// rider's player and team (04-capabilities/interaction.md, A free building takes its riders'
    /// side).
    pub(crate) fn enter(world: &mut World, rider: Entity, container: Entity) -> bool {
        // The rider walked on into its container until now, and stands whether it enters or not
        // (04-capabilities/interaction.md, A rider walks on into its container).
        if let Some(mut destination) = world.get_mut::<Destination>(rider) {
            Destination::route_to(&mut destination, None);
        }
        let Some(room) = Self::admits(world, rider, container) else {
            return false;
        };
        // A container in the air takes no rider: the rider waits on the ground for it to land
        // (04-capabilities/navigation.md, A flier lands for its riders).
        if !Self::grounded(world, container) {
            let id = *world
                .get::<StableId>(rider)
                .expect("a rider has a stable id");
            let mut boarding = world
                .get_mut::<Boarding>(container)
                .expect("a container holds who comes to it");
            boarding.wait(id);
            return false;
        }
        // A container of changes lets its rider out for the one that comes, as Zero Hour's
        // `RiderChangeContain` kicks its rider out (04-capabilities/interaction.md, A rider may
        // change its container).
        let swaps = Self::spec(world, container).is_some_and(|spec| !spec.changes.is_empty());
        if swaps {
            Containers::give_way(world, container);
        }
        let rider_unit = world.entity(rider);
        let id = *rider_unit
            .get::<StableId>()
            .expect("a rider has a stable id");
        let team = *rider_unit.get::<Team>().expect("a rider has a team");
        let owner = rider_unit.get::<Owner>().copied();
        let container_unit = world.entity(container);
        let container_id = *container_unit
            .get::<StableId>()
            .expect("a container has a stable id");
        let held_team = *container_unit
            .get::<Team>()
            .expect("a container has a team");
        let held_owner = container_unit.get::<Owner>().copied();
        let spec = Self::spec(world, container).expect("a container takes riders by its spec");
        let first = world
            .get::<Self>(container)
            .expect("a container holds its riders")
            .is_empty();
        let takes_side = first && spec.capture && held_owner.is_none() && owner.is_some();
        let tags = rider_unit
            .get::<UnitTags>()
            .map_or(TagSet::NONE, |tags| tags.tags);
        let held_tags = container_unit
            .get::<UnitTags>()
            .map_or(TagSet::NONE, |tags| tags.tags);
        let fires = spec.rider_fires(tags, held_tags);
        let sees = spec.sight;
        let works = (rider_unit.get::<UnitType>()).and_then(|&unit_type| spec.work_of(unit_type));
        let points = spec.fire.points().len();
        let mut riders = world
            .get_mut::<Self>(container)
            .expect("a container holds its riders");
        riders.take(id, room, points);
        let point = riders.iter().last().and_then(|rider| rider.point);
        if takes_side {
            riders.hold_from(HeldFrom {
                owner: held_owner.map(Owner::player_slot),
                team: held_team,
            });
        }
        let points = Self::spec(world, container).map_or(&[][..], |spec| spec.fire.points());
        let place = ContainerFrame::of_unit(world, container).rider_at(points, point);
        let mut unit = world.entity_mut(rider);
        *unit.get_mut::<Position>().expect("a rider stands") = Position::from(place);
        RiderParts {
            riding: Riding::new(container_id),
            team,
            fires,
            sees,
            works,
        }
        .give(&mut unit);
        if takes_side {
            let owner = owner.expect("a free building takes a player's side");
            world.change_side(container, Some(owner), team);
        }
        Containers::holding(world, container, true);
        true
    }

    /// The room the rider of `rider` takes of the container of `container`, when the container
    /// takes it: its tags open it, `holding` as its riders now stand, as a rider that entered
    /// earlier in the tick turned it before the tags derive again (04-capabilities/interaction.md,
    /// A bunker is an entry a tag opens).
    fn admits(world: &World, rider: Entity, container: Entity) -> Option<u32> {
        let spec = Self::spec(world, container)?;
        let (rider_unit, container_unit) = (world.entity(rider), world.entity(container));
        let living = |unit: &EntityRef<'_>| {
            !unit.contains::<Dead>() && unit.get::<Life>().is_none_or(|life| !life.is_empty())
        };
        // A container its scuttle dooms takes no rider (04-capabilities/interaction.md, An empty
        // container may fall).
        let scuttled = spec.scuttle.is_some() && container_unit.contains::<TimedDeath>();
        if rider == container
            || !living(&rider_unit)
            || !living(&container_unit)
            || scuttled
            || rider_unit.contains::<Riding>()
        {
            return None;
        }
        let size = rider_unit
            .get::<UnitType>()
            .and_then(|&unit_type| world.resource::<ById<UnitType, RiderSize>>().get(unit_type))?;
        let full = container_unit
            .get::<Life>()
            .is_some_and(|life| Self::at_most(life, spec.full));
        let team = *rider_unit.get::<Team>()?;
        let relation = world
            .relations()
            .between(*container_unit.get::<Team>()?, team);
        let tags = rider_unit
            .get::<UnitTags>()
            .map_or(TagSet::NONE, |tags| tags.tags);
        let riders = container_unit.get::<Self>()?;
        let holding = Interaction::HOLDING.tag();
        let container_tags = container_unit
            .get::<UnitTags>()
            .map_or(TagSet::NONE, |tags| tags.tags);
        let container_tags = if riders.is_empty() {
            container_tags.without(holding)
        } else {
            container_tags.with(holding)
        };
        if !spec.opens(container_tags) {
            return None;
        }
        let owner = rider_unit.get::<Owner>().map(|owner| owner.player_slot());
        let held_by = container_unit
            .get::<Owner>()
            .map(|owner| owner.player_slot());
        let side = spec.sides(held_by, owner);
        let room = spec.counts.room_of(size.get());
        // A network's riders fill the capacity of each of its containers together
        // (04-capabilities/interaction.md, A container may share its riders with its player's
        // others), and a container of changes takes a rider of a change in place of the one it
        // holds (04-capabilities/interaction.md, A rider may change its container).
        let changes = &spec.changes;
        let changes_it = changes.is_empty()
            || (rider_unit.get::<UnitType>())
                .is_some_and(|&typed| changes.iter().any(|change| change.unit_type == typed));
        let held = match held_by.filter(|_| spec.network) {
            _ if !changes.is_empty() => 0,
            Some(player) => {
                let mut network = Network::default();
                network.gather_world(world, player);
                network.room(world)
            }
            None => riders.room(),
        };
        let fits = held + u64::from(room) <= u64::from(spec.capacity);
        let hurt = spec.takes_life(rider_unit.get::<Life>());
        (!full && spec.admits(relation, tags) && side && fits && hurt && changes_it).then_some(room)
    }

    /// Whether the unit of `entity` stands on the ground, as a flier that landed does.
    pub(crate) fn grounded(world: &World, entity: Entity) -> bool {
        let at = world.get::<Position>(entity).expect("a container stands");
        Self::stands(at.get(), world.entity(entity).contains::<FlightGoal>())
    }

    /// Whether a unit at `at`, a flier when it `flies`, stands on the ground: one that does not
    /// fly always, as its height is its map's, and a flier at no height above the ground, as its
    /// flight places it.
    pub(crate) const fn stands(at: Vec3, flies: bool) -> bool {
        !flies || at.y.to_bits() <= 0
    }

    /// The `enter` of the container of `container`'s type.
    fn spec(world: &World, container: Entity) -> Option<&EnterSpec> {
        let unit_type = world.get::<UnitType>(container)?;
        world
            .resource::<ById<UnitType, EnterSpec>>()
            .get(*unit_type)
    }

    /// Whether `life` is at most `share` of its most, as Zero Hour's body is really damaged at
    /// its threshold's ratio and below it (`calcDamageState`); never for no share.
    pub(crate) fn at_most(life: &Life, share: Share) -> bool {
        !share.is_zero() && life.current() <= share.of_num(life.max())
    }
}

#[cfg(test)]
mod tests {
    use campfire_math::Num;

    use super::*;

    #[test]
    fn a_unit_that_does_not_fly_stands_at_any_height_and_a_flier_at_none() {
        // A height of a spatial map's place, 5 m, leaves a walker on the ground; a flier stands
        // at no height above the ground alone.
        let at = |y: i64| Vec3::new(Num::ZERO, Num::int(y), Num::ZERO);
        assert!(Riders::stands(at(5), false));
        assert!(Riders::stands(at(0), true));
        assert!(!Riders::stands(at(1), true));
    }
}
