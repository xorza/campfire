use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::entity::Entity;
use bevy_ecs::entity_disabling::Disabled;
use bevy_ecs::observer::On;
use bevy_ecs::query::{Added, Allow, Changed, Has, Or, QueryState, With, Without};
use bevy_ecs::system::{Commands, Local, ParamSet, Query, Res, ResMut};
use bevy_ecs::world::World;
use campfire_actions::{
    ActionProgress, ActionSlots, ActionTarget, AttackAim, InProgress, ProgressDues, ProgressIndexes,
};
use campfire_common::PlayerSlot;
use campfire_declarations::ById;
use campfire_math::{Num, SinCos, Vec3};
use campfire_names::Filter;
use campfire_sim::{
    DueIndex, DueUnit, EntityIndex, IdAllocator, PassesResumed, Position, SimTick, SimWorld,
    StableId, UnitDues,
};
use campfire_stats::{Held, HeldModifiers};
use campfire_units::{
    Body, BreakTicks, Cargoes, Dead, Facing, FiringRider, FiringRiders, FlightGoal, LeaveCause,
    Leaving, Life, MapBook, MoveStep, OpenCellAsk, OpenCellRun, OpenCellStand, OrderKind, Owner,
    RiderTypes, RidersCalledOut, SeeingRider, SpawnAt, StatusTags, StealthRider, TagBook,
    TimedDeath, UnitOrdered, UnitsWorld, Walk, WorkingRider,
};
use campfire_values::{Allegiance, Rank, TagSet, Team, UnitTags, UnitType};

use crate::Interaction;
use crate::boarding::Boarding;
use crate::enter_spec::EnterSpec;
use crate::fire_point::FirePoint;
use crate::network::Network;
use crate::rider_size::RiderSize;
use crate::riders::{Rider, Riders};
use crate::riding::{RiderParts, Riding, SpawnsInside};

/// The containers' passes: the exits their orders and their falls ask for, the riders they carry,
/// and the riders they spawn with (04-capabilities/interaction.md, A rider leaves at a free cell by
/// the container; 04-capabilities/interaction.md, A container's fall hurts its riders).
#[derive(Debug)]
pub(crate) struct Containers;

/// The containers that died this tick, with their stable ids.
type Fallen = QueryState<(Entity, &'static StableId), (With<Riders>, Added<Dead>)>;

/// The living containers whose life changed this tick, with their stable ids, lives and types.
type Hurt = QueryState<
    (Entity, &'static StableId, &'static Life, &'static UnitType),
    (With<Riders>, Changed<Life>, Without<Dead>),
>;

/// The containers that moved or turned this tick, or whose riders changed.
type Moved<'w, 's> = Query<
    'w,
    's,
    (
        &'static Position,
        Option<&'static Facing>,
        &'static Riders,
        &'static UnitType,
    ),
    Or<(Changed<Position>, Changed<Facing>, Changed<Riders>)>,
>;

/// The riders whose lives changed this tick, with their stable ids and their containers.
type Healed<'w, 's> = Query<
    'w,
    's,
    (&'static StableId, &'static Life, &'static Riding),
    (Changed<Life>, Allow<Disabled>),
>;

/// The firing riders whose targets changed this tick.
type Retargeted<'w, 's> = Query<
    'w,
    's,
    (
        &'static StableId,
        &'static Riding,
        &'static ActionProgress,
        &'static mut Position,
    ),
    (With<FiringRider>, Changed<ActionProgress>, Allow<Disabled>),
>;

/// The containers, with their places, their facings and their riders.
type Holders<'w, 's> = Query<
    'w,
    's,
    (
        &'static Position,
        Option<&'static Facing>,
        &'static mut Riders,
        &'static UnitType,
    ),
    Without<Riding>,
>;

/// The living units in the world that may come to a container, with their actions.
type Boarders<'w, 's> = Query<
    'w,
    's,
    (&'static mut ActionProgress, &'static ActionSlots),
    (Without<Dead>, Without<Riding>),
>;

/// The living containers whose tags changed, with their riders and their types.
type Retagged<'w, 's> = Query<
    'w,
    's,
    (&'static Riders, &'static UnitType, &'static UnitTags),
    (Changed<UnitTags>, Without<Dead>),
>;

/// The containers that fly, with their places and their flight goals.
type Landers<'w, 's> = Query<
    'w,
    's,
    (
        &'static StableId,
        &'static Riders,
        &'static mut Boarding,
        &'static Position,
        &'static mut FlightGoal,
        &'static UnitType,
    ),
    Without<Dead>,
>;

/// The living containers that moved this tick, with their stable ids, types and places, whether
/// they fly, and their riders.
type Alighting<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static StableId,
        &'static UnitType,
        &'static Position,
        Has<FlightGoal>,
        &'static mut Riders,
    ),
    (Changed<Position>, Without<Dead>),
>;

/// A container's place and facing, which its fire points turn with.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ContainerFrame {
    at: Vec3,
    turn: SinCos,
}

impl ContainerFrame {
    /// The frame of the container of `entity`.
    pub(crate) fn of_unit(world: &World, entity: Entity) -> Self {
        let at = world
            .get::<Position>(entity)
            .expect("a container stands")
            .get();
        Self::of(at, world.get::<Facing>(entity))
    }

    fn of(at: Vec3, facing: Option<&Facing>) -> Self {
        let angle = facing.map_or(Num::ZERO, |facing| facing.degrees());
        Self {
            at,
            turn: SinCos::of_degrees(angle),
        }
    }

    /// Where a rider of the fire point `point` of `points` stands, or with none the container.
    pub(crate) fn rider_at(self, points: &[[Num; 2]], point: Option<FirePoint>) -> Vec3 {
        point.map_or(self.at, |at| self.place(points[at.index()]))
    }

    /// The point `[x, z]` of the frame, turned with it from `x` towards `−z`, at its height.
    pub(crate) const fn place(self, [x, z]: [Num; 2]) -> Vec3 {
        let turned = Vec3::new(x, Num::ZERO, z).rotated_y(self.turn);
        self.at
            .checked_add(turned)
            .expect("a fire point within the bound of a place")
    }
}

/// The living containers a network gathers from: each one's entity, stable id, owner and type.
type NetworkUnits<'w, 's> = Query<
    'w,
    's,
    (Entity, &'static StableId, &'static Owner, &'static UnitType),
    (With<Riders>, Without<Dead>),
>;

/// The containers whose riders changed, with the types of their riders.
type ChangedRiders<'w, 's> =
    Query<'w, 's, (&'static Riders, &'static mut RiderTypes), (Changed<Riders>, Without<Dead>)>;

/// The riders' types, out of the world.
type RidingTypes<'w, 's> = Query<'w, 's, &'static UnitType, (With<Riding>, Allow<Disabled>)>;

/// The riders' places, out of the world.
type RiderPlaces<'w, 's> = Query<'w, 's, &'static mut Position, (With<Riding>, Allow<Disabled>)>;

/// A container and where it stands, for the riders it carries. Scratch.
#[derive(Debug, Default)]
pub(crate) struct CarriedRiders(Vec<(Vec3, StableId)>);

impl Containers {
    /// The observer of an order to a container, on the server, which keeps the exits' index: an
    /// exit, an evacuation or an attack runs as the observers' commands apply.
    pub(crate) fn ordered(
        ordered: On<'_, '_, UnitOrdered>,
        containers: Query<'_, '_, (), (With<Riders>, Without<Dead>)>,
        index: Option<Res<'_, DueIndex<Riders>>>,
        mut commands: Commands<'_, '_>,
    ) {
        // The exits are the server's, whose riders come back by replication.
        let (entity, order) = (ordered.entity, ordered.order);
        let exits = matches!(
            order,
            OrderKind::Exit { .. } | OrderKind::Evacuate | OrderKind::Attack
        );
        if exits && index.is_some() && containers.contains(entity) {
            commands.queue(move |world: &mut World| Self::order(world, entity, order));
        }
    }

    /// Runs `order` on the container of `entity`, while it lives: its rider, or each, or each of an
    /// assault transport whose life lies above its share, leaves after the riders that leave
    /// before it, as its exits come due; an exit of a unit that does not ride in it does nothing
    /// (04-capabilities/interaction.md, A transport may assault). A network container gathers the
    /// riders it lets out from its player's network first, as a rider of a network leaves by the
    /// container ordered to let it out (04-capabilities/interaction.md, A container may share its
    /// riders with its player's others).
    fn order(world: &mut World, entity: Entity, order: OrderKind) {
        let living = world
            .get_entity(entity)
            .is_ok_and(|unit| !unit.contains::<Dead>());
        let Some(spec) = Self::spec(world, entity).filter(|_| living) else {
            return;
        };
        let (network, assault) = (spec.network, spec.assault);
        let gathers = matches!(order, OrderKind::Exit { .. } | OrderKind::Evacuate);
        if network && gathers {
            Self::gather(world, entity, order);
        }
        let riders = world.get::<Riders>(entity).expect("a container");
        let fit: Vec<StableId> = match (order, assault) {
            (OrderKind::Attack, Some(share)) => {
                let index = world.resource::<EntityIndex>();
                let fits = |id: StableId| {
                    let life = index.get(id).and_then(|rider| world.get::<Life>(rider));
                    life.is_some_and(|life| !Riders::at_most(life, share))
                };
                riders
                    .iter()
                    .map(|rider| rider.id)
                    .filter(|&id| fits(id))
                    .collect()
            }
            _ => Vec::new(),
        };
        let id = *world
            .get::<StableId>(entity)
            .expect("a container has a stable id");
        UnitDues::<Riders>::with(world, id, entity, |world, dues| {
            let mut riders = world.get_mut::<Riders>(entity).expect("a container");
            // The part is marked changed only as a rider is let out, so an order that lets none
            // out sends nothing.
            let held = riders.bypass_change_detection();
            let any = match order {
                OrderKind::Exit { rider } => held.let_out(rider),
                OrderKind::Evacuate => held.let_out_each(|_| true),
                _ => held.let_out_each(|rider| fit.contains(&rider)),
            };
            if any {
                riders.set_changed();
                dues.push(riders.exit_due());
            }
        });
    }

    /// Gathers into the network container of `entity` the riders of its player's network that
    /// `order`, an exit or an evacuation, lets out: the rider an exit names, or every rider of an
    /// evacuation, each from the container it rides in.
    fn gather(world: &mut World, entity: Entity, order: OrderKind) {
        debug_assert!(
            matches!(order, OrderKind::Exit { .. } | OrderKind::Evacuate),
            "an exit or an evacuation gathers"
        );
        let Some(player) = world.get::<Owner>(entity).map(|owner| owner.player_slot()) else {
            return;
        };
        let mut network = Network::default();
        network.gather_world(world, player);
        let mut passed = Vec::new();
        for from in network.entities().filter(|&from| from != entity) {
            passed.clear();
            let riders = world.get::<Riders>(from).expect("a network container");
            passed.extend(
                riders
                    .iter()
                    .map(|rider| rider.id)
                    .filter(|&rider| match order {
                        OrderKind::Exit { rider: named } => rider == named,
                        _ => true,
                    }),
            );
            for &rider in &passed {
                Self::pass(world, rider, from, entity);
            }
        }
    }

    /// Passes the riders of the network container of `container` to the first other container
    /// of its player's network but those of `but`, as Zero Hour's `TunnelTracker` counts a fallen
    /// tunnel's riders in the first tunnel left; whether one took them, none of its player's last
    /// (04-capabilities/interaction.md, A network's fallen container passes its riders on).
    fn pass_on(world: &mut World, container: Entity, but: &[Entity]) -> bool {
        let Some(player) = world
            .get::<Owner>(container)
            .map(|owner| owner.player_slot())
        else {
            return false;
        };
        let mut network = Network::default();
        network.gather_world(world, player);
        let Some(heir) = network.first_but(but) else {
            return false;
        };
        let riders = world.get::<Riders>(container).expect("a container");
        let passed: Vec<StableId> = riders.iter().map(|rider| rider.id).collect();
        for rider in passed {
            Self::pass(world, rider, container, heir);
        }
        true
    }

    /// Passes `rider` from the container of `from` to that of `to`, after its riders: it takes
    /// the room its size takes of `to`, rides in `to` with the marks `to` gives a rider, and
    /// `from` gives back what its riders took once empty (04-capabilities/interaction.md, A
    /// container may share its riders with its player's others).
    fn pass(world: &mut World, rider: StableId, from: Entity, to: Entity) {
        let dropped = world
            .get_mut::<Riders>(from)
            .expect("a container")
            .drop_rider(rider);
        debug_assert!(dropped, "a rider passes from the container it rides in");
        let unit = (world.resource::<EntityIndex>().get(rider)).expect("a rider the match holds");
        let rider_unit = world.entity(unit);
        let rider_type = rider_unit.get::<UnitType>().copied();
        let size = rider_type
            .and_then(|unit_type| world.resource::<ById<UnitType, RiderSize>>().get(unit_type));
        let tags = (rider_unit.get::<UnitTags>()).map_or(TagSet::NONE, |tags| tags.tags);
        let team = *rider_unit.get::<Team>().expect("a rider has a team");
        let held = world
            .get::<UnitTags>(to)
            .map_or(TagSet::NONE, |tags| tags.tags);
        let id = *world
            .get::<StableId>(to)
            .expect("a container has a stable id");
        let spec = Self::spec(world, to).expect("a container takes riders by its spec");
        let room = spec.counts.room_of(size.map_or(1, |size| size.get()));
        let points = spec.fire.points().len();
        let parts = RiderParts {
            riding: Riding::new(id),
            team,
            fires: spec.rider_fires(tags, held),
            sees: spec.sight,
            works: rider_type.and_then(|rider_type| spec.work_of(rider_type)),
        };
        let mut riders = world.get_mut::<Riders>(to).expect("a container");
        riders.take(rider, room, points);
        let mut out = world.entity_mut(unit);
        out.remove::<(FiringRider, SeeingRider, WorkingRider)>();
        parts.give(&mut out);
        Self::holding(world, to, true);
        Self::emptied(world, from);
    }

    /// Lets out each rider whose exit came, of the containers the index holds due, by their stable
    /// ids, each its container's exit time after the one before, at the free cell nearest its
    /// container (04-capabilities/interaction.md, A rider leaves at a free cell by the container).
    pub(crate) fn let_out(world: &mut World, mut taken: Local<'_, Vec<DueUnit>>) {
        let now = world.resource::<SimTick>().start();
        taken.clear();
        world
            .resource_mut::<DueIndex<Riders>>()
            .take_due(now, &mut taken);
        for &DueUnit { id, entity } in &*taken {
            let Some((exit, scuttle)) =
                Self::spec(world, entity).map(|spec| (spec.exit, spec.scuttle))
            else {
                continue;
            };
            if world.entity(entity).contains::<Dead>() {
                continue;
            }
            // A container in the air lets no rider out: it lands, and they leave on the ground
            // (04-capabilities/navigation.md, A flier lands for its riders).
            if !Riders::grounded(world, entity) {
                UnitDues::<Riders>::with(world, id, entity, |world, dues| {
                    let riders = world
                        .get::<Riders>(entity)
                        .expect("a container holds riders");
                    dues.push(riders.exit_due());
                });
                continue;
            }
            let mut left = false;
            while let Some(rider) = world
                .get_mut::<Riders>(entity)
                .and_then(|mut riders| riders.leave(now, exit))
            {
                let inside = world
                    .get::<Riders>(entity)
                    .expect("a container")
                    .iter()
                    .len();
                Self::put_out(world, entity, LeftRider { id: rider, inside });
                left = true;
            }
            // A container its last rider left alive dies its scuttle's time after, as Zero Hour's
            // `RiderChangeContain` topples the bike its rider got off
            // (04-capabilities/interaction.md, An empty container may fall).
            let empty = world.get::<Riders>(entity).expect("a container").is_empty();
            if let Some(scuttle) = scuttle.filter(|_| left && empty) {
                let at = now.after(scuttle);
                let sooner = world
                    .get::<TimedDeath>(entity)
                    .is_none_or(|due| due.tick() > at);
                if sooner {
                    world.entity_mut(entity).insert(TimedDeath::at(at));
                }
            }
            Self::emptied(world, entity);
            UnitDues::<Riders>::with(world, id, entity, |world, dues| {
                let riders = world
                    .get::<Riders>(entity)
                    .expect("a container holds riders");
                dues.push(riders.exit_due());
            });
        }
    }

    /// Starts the exit of every rider of each container that lands its riders and stood on the
    /// ground this tick, as Zero Hour's parachute lets its rider out as it touches the ground
    /// (`ParachuteContain::onCollide`) (04-capabilities/interaction.md, A parachute is a flying
    /// container).
    pub(crate) fn alight(
        mut containers: Alighting<'_, '_>,
        specs: Res<'_, ById<UnitType, EnterSpec>>,
        mut index: ResMut<'_, DueIndex<Riders>>,
    ) {
        for (entity, &id, &unit_type, position, flies, mut riders) in &mut containers {
            let lands = specs.get(unit_type).is_some_and(|spec| spec.lands);
            let stays = !riders.is_empty() && !riders.any_leaves();
            if lands && stays && Riders::stands(position.get(), flies) {
                riders.evacuate();
                UnitDues::new(&mut index, id, entity).push(riders.exit_due());
            }
        }
    }

    /// Lets every rider out of each container that died this tick, each dealt its container's
    /// `damage` share of its life's most, which dies at all of it, as Zero Hour's
    /// `OpenContain::onDie`; and starts the exit of every rider of each living container whose
    /// life fell to its `full` share, as `GarrisonContain::onBodyDamageStateChange`
    /// (04-capabilities/interaction.md, A container's fall hurts its riders).
    pub(crate) fn fall(
        world: &mut World,
        dead: &mut Fallen,
        hurt: &mut Hurt,
        mut fallen: Local<'_, Vec<(StableId, Entity)>>,
    ) {
        fallen.clear();
        fallen.extend(dead.iter(world).map(|(entity, &id)| (id, entity)));
        fallen.sort_unstable();
        for &(_, container) in &*fallen {
            let Some(spec) = Self::spec(world, container) else {
                continue;
            };
            let (damage, network) = (spec.damage, spec.network);
            // A network's container passes its riders on, its player's last takes them out of the
            // match with no death (04-capabilities/interaction.md, A network's fallen container
            // passes its riders on).
            if network {
                if !Self::pass_on(world, container, &[container]) {
                    Self::remove_riders(world, &[container]);
                }
                continue;
            }
            let riders = world
                .get_mut::<Riders>(container)
                .expect("a container holds riders")
                .empty();
            let count = riders.len();
            for (at, rider) in riders.into_iter().enumerate() {
                let left = LeftRider {
                    id: rider.id,
                    inside: count - 1 - at,
                };
                let Some(entity) = Self::put_out(world, container, left) else {
                    continue;
                };
                if let Some(mut life) = world.get_mut::<Life>(entity) {
                    let dealt = damage.of_num(life.max());
                    life.take(dealt);
                }
            }
            Self::emptied(world, container);
        }
        fallen.clear();
        let specs = world.resource::<ById<UnitType, EnterSpec>>();
        fallen.extend(
            hurt.iter(world)
                .filter(|&(_, _, life, &unit_type)| {
                    (specs.get(unit_type)).is_some_and(|spec| Riders::at_most(life, spec.full))
                })
                .map(|(entity, &id, ..)| (id, entity)),
        );
        for &(id, container) in &*fallen {
            UnitDues::<Riders>::with(world, id, container, |world, dues| {
                let mut riders = world.get_mut::<Riders>(container).expect("a container");
                if !riders.is_empty() {
                    riders.evacuate();
                    dues.push(riders.exit_due());
                }
            });
        }
    }

    /// Lets out each rider of a container that heals whose life came whole this tick, after the
    /// riders that leave before it, as Zero Hour's `HealContain::update` lets a healed rider out
    /// (04-capabilities/interaction.md, A container may heal its riders whole).
    pub(crate) fn heal_out(
        healed: Healed<'_, '_>,
        mut containers: Query<'_, '_, (Entity, &StableId, &UnitType, &mut Riders), Without<Dead>>,
        (units, specs): (Res<'_, EntityIndex>, Res<'_, ById<UnitType, EnterSpec>>),
        mut index: ResMut<'_, DueIndex<Riders>>,
    ) {
        for (&rider, life, riding) in &healed {
            if !life.is_whole() {
                continue;
            }
            let container = units.get(riding.container());
            let Some(Ok((entity, &id, &unit_type, mut riders))) =
                container.map(|container| containers.get_mut(container))
            else {
                continue;
            };
            let heals = specs.get(unit_type).is_some_and(|spec| spec.heals);
            let stays = riders.iter().any(|held| held.id == rider && !held.leaves);
            if heals && stays {
                riders.let_out(rider);
                UnitDues::new(&mut index, id, entity).push(riders.exit_due());
            }
        }
    }

    /// Puts each rider where its container stands, or at its fire point of its container's frame,
    /// of the containers that moved or turned this tick or whose riders changed, as a rider's place
    /// is its container's while it rides (04-capabilities/combat.md, A container may let its riders
    /// fire).
    pub(crate) fn carry(
        mut units: ParamSet<'_, '_, (Moved<'_, '_>, RiderPlaces<'_, '_>)>,
        (index, specs): (Res<'_, EntityIndex>, Res<'_, ById<UnitType, EnterSpec>>),
        mut carried: Local<'_, CarriedRiders>,
    ) {
        carried.0.clear();
        for (position, facing, riders, &unit_type) in &units.p0() {
            let points = specs
                .get(unit_type)
                .map_or(&[][..], |spec| spec.fire.points());
            let frame = ContainerFrame::of(position.get(), facing);
            let stands = position.get();
            carried.0.extend(riders.iter().map(|rider| {
                let at = rider
                    .point
                    .map_or(stands, |at| frame.place(points[at.index()]));
                (at, rider.id)
            }));
        }
        let mut riders = units.p1();
        for &(at, rider) in &carried.0 {
            if let Some(mut position) = index
                .get(rider)
                .and_then(|rider| riders.get_mut(rider).ok())
            {
                position.set_if_neq(Position::from(at));
            }
        }
    }

    /// Moves each firing rider of a container of fire points whose target changed to the free
    /// point nearest its target, when it is nearer than its own, there at once
    /// (04-capabilities/combat.md, A container may let its riders fire).
    pub(crate) fn aim(
        mut firing: Retargeted<'_, '_>,
        mut containers: Holders<'_, '_>,
        targets: Query<'_, '_, &Position, (Without<Riding>, Without<Riders>)>,
        (index, specs): (Res<'_, EntityIndex>, Res<'_, ById<UnitType, EnterSpec>>),
        mut placed: Local<'_, Vec<Vec3>>,
    ) {
        for (&id, riding, progress, mut position) in &mut firing {
            let Some(aim) = progress.aimed_at() else {
                continue;
            };
            let Some(container) = index.get(riding.container()) else {
                continue;
            };
            let Ok((at, facing, mut riders, &unit_type)) = containers.get_mut(container) else {
                continue;
            };
            let points = specs
                .get(unit_type)
                .map_or(&[][..], |spec| spec.fire.points());
            let target = match aim {
                AttackAim::Ground(at) => at,
                AttackAim::Enemy(unit) | AttackAim::Forced(unit) => {
                    let at = index.get(unit).and_then(|unit| targets.get(unit).ok());
                    let Some(at) = at else {
                        continue;
                    };
                    at.get()
                }
            };
            if points.is_empty() {
                continue;
            }
            let frame = ContainerFrame::of(at.get(), facing);
            placed.clear();
            placed.extend(points.iter().map(|&point| frame.place(point)));
            // The part is marked changed only as a point moves, so a retarget that keeps it is
            // not sent and hashed again, nor its riders placed again.
            if riders.bypass_change_detection().aim(id, &placed, target) {
                riders.set_changed();
                let point = riders
                    .iter()
                    .find(|rider| rider.id == id)
                    .and_then(|rider| rider.point);
                let stands = at.get();
                let to = point.map_or(stands, |point| placed[point.index()]);
                position.set_if_neq(Position::from(to));
            }
        }
    }

    /// Lands each container that flies while a unit comes to it or waits for it, or a rider waits
    /// to leave it, once it walks nowhere, where its body has room on the ground, and lifts it
    /// again once none does; once it is on the ground, each unit that waits for it enters again,
    /// and a unit that took another order or went comes no more (04-capabilities/navigation.md, A
    /// flier lands for its riders; 04-capabilities/navigation.md, A flier lands where Zero Hour's
    /// transport lands).
    pub(crate) fn land(
        mut fliers: Landers<'_, '_>,
        mut boarders: Boarders<'_, '_>,
        (index, specs): (Res<'_, EntityIndex>, Res<'_, ById<UnitType, EnterSpec>>),
        mut indexes: ProgressIndexes<'_>,
    ) {
        for (&id, riders, mut boarding, position, mut goal, &unit_type) in &mut fliers {
            let Some(spec) = specs.get(unit_type) else {
                continue;
            };
            let grounded = Riders::stands(position.get(), true);
            if boarding.is_empty() && !riders.any_leaves() && !boarding.lands() {
                continue;
            }
            if !boarding.is_empty() {
                boarding.boarders_mut().retain_mut(|boarder| {
                    let Some((entity, (mut progress, slots))) = index
                        .get(boarder.id)
                        .and_then(|entity| Some((entity, boarders.get_mut(entity).ok()?)))
                    else {
                        return false;
                    };
                    let entry = slots
                        .indexed()
                        .find(|(_, slot)| slot.action == Some(spec.action))
                        .map(|(at, _)| at);
                    let coming = progress.in_progress().is_some_and(|underway| {
                        matches!(underway, InProgress::Order { aim, .. }
                        if aim.target == ActionTarget::Unit(id) && Some(aim.slot) == entry)
                    });
                    if !boarder.waits {
                        return coming;
                    }
                    // A unit that waits and took another order comes no more.
                    if progress.in_progress().is_some() && !coming {
                        return false;
                    }
                    if grounded && let Some(slot) = entry {
                        progress.order(
                            slot,
                            ActionTarget::Unit(id),
                            &mut indexes.of(boarder.id, entity),
                        );
                        boarder.waits = false;
                    }
                    true
                });
            }
            let lands = !boarding.is_empty() || riders.any_leaves();
            if lands {
                if !goal.is_landing() {
                    *goal = FlightGoal::Land;
                }
            } else if boarding.lands() {
                goal.set_if_neq(FlightGoal::Height);
            }
            if boarding.lands() != lands {
                boarding.set_lands(lands);
            }
        }
    }

    /// Holds each container's modifier on each of its riders this tick, from the container, in a
    /// match with stats (04-capabilities/combat.md, A container's modifier holds on its riders),
    /// and on a container of changes the modifier of its first rider's type, from the rider
    /// (04-capabilities/interaction.md, A rider may change its container).
    pub(crate) fn hold(
        containers: Query<'_, '_, (&StableId, &Riders, &UnitType), Without<Dead>>,
        (index, rider_types): (Res<'_, EntityIndex>, RidingTypes<'_, '_>),
        specs: Res<'_, ById<UnitType, EnterSpec>>,
        held: Option<ResMut<'_, HeldModifiers>>,
    ) {
        let Some(mut held) = held else {
            return;
        };
        for (&id, riders, &unit_type) in &containers {
            let Some(spec) = specs.get(unit_type) else {
                continue;
            };
            if let Some(modifier) = spec.modifier {
                for rider in riders.iter() {
                    held.hold(Held {
                        target: rider.id,
                        modifier,
                        source: Some(id),
                        action: None,
                        rank: Rank::FIRST,
                    });
                }
            }
            let first = riders.iter().next().filter(|_| !spec.changes.is_empty());
            let Some(first) = first else {
                continue;
            };
            let typed = index
                .get(first.id)
                .and_then(|rider| rider_types.get(rider).ok());
            let change = typed
                .and_then(|&typed| spec.changes.iter().find(|change| change.unit_type == typed));
            if let Some(change) = change {
                held.hold(Held {
                    target: id,
                    modifier: change.modifier,
                    source: Some(first.id),
                    action: None,
                    rank: Rank::FIRST,
                });
            }
        }
    }

    /// Records on each container of a stealth, which holds its break ticks, the tick a rider that
    /// fires from it aims at a target, as Zero Hour's `RIDERS_ATTACKING` asks of its riders
    /// (04-capabilities/vision.md, A break comes by a contract).
    pub(crate) fn expose(
        tick: Res<'_, SimTick>,
        index: Res<'_, EntityIndex>,
        mut containers: Query<'_, '_, (&Riders, &mut BreakTicks), Without<Dead>>,
        riders: Query<'_, '_, &ActionProgress, (With<FiringRider>, Allow<Disabled>)>,
    ) {
        let now = tick.start();
        for (riders_of, mut ticks) in &mut containers {
            let attacks = |rider: &Rider| {
                let progress = index.get(rider.id).and_then(|rider| riders.get(rider).ok());
                progress.is_some_and(|progress| progress.aimed_at().is_some())
            };
            if riders_of.iter().any(attacks) {
                ticks.rider_attacks(now);
            }
        }
    }

    /// Records on each container that hides by its rider's stealth its first rider, as this tick's
    /// entries and exits left it (04-capabilities/vision.md, A container may hide as its rider
    /// does).
    pub(crate) fn lead(mut containers: Query<'_, '_, (&Riders, &mut StealthRider), Without<Dead>>) {
        for (riders, mut lead) in &mut containers {
            let first = riders.iter().next().map(|rider| rider.id);
            lead.set_if_neq(StealthRider::new(first));
        }
    }

    /// Records on each container whose riders may fire its riders that fire, as this tick's entries
    /// and exits left them and the last tick's arming marked them, for orders to pass the
    /// container's attack to (04-capabilities/interaction.md, A container's attack is its riders').
    pub(crate) fn muster(
        index: Res<'_, EntityIndex>,
        mut containers: Query<'_, '_, (&Riders, &mut FiringRiders), Without<Dead>>,
        firing: Query<'_, '_, (), (With<FiringRider>, Allow<Disabled>)>,
    ) {
        for (riders, mut held) in &mut containers {
            let fires = |rider: &&Rider| index.get(rider.id).is_some_and(|at| firing.contains(at));
            let ids = || riders.iter().filter(fires).map(|rider| rider.id);
            if !held.iter().eq(ids()) {
                held.set(ids());
            }
        }
    }

    /// Records on each container whose riders changed this tick their types, in their order, for
    /// orders to rank the container by (04-capabilities/control.md, A unit may rank its targets by a
    /// set of priorities).
    pub(crate) fn list_types(
        index: Res<'_, EntityIndex>,
        mut containers: ChangedRiders<'_, '_>,
        types: RidingTypes<'_, '_>,
    ) {
        for (riders, mut held) in &mut containers {
            let of = |rider: &Rider| types.get(index.get(rider.id)?).ok().copied();
            let listed = || riders.iter().filter_map(of);
            if !held.iter().eq(listed()) {
                held.set(listed());
            }
        }
    }

    /// Orders each rider that works inside its work, of no target, while nothing is under way, as
    /// Zero Hour's `InternetHackContain` orders its rider to hack as it enters and the hack runs
    /// until told otherwise; the entry's own cast ends after the effect that put the rider inside,
    /// so the order waits for this pass (04-capabilities/interaction.md, A rider may work inside).
    pub(crate) fn work(mut riders: WorkingRiders<'_, '_>, mut indexes: ProgressIndexes<'_>) {
        for (entity, &id, work, slots, mut progress) in &mut riders {
            if progress.in_progress().is_some() {
                continue;
            }
            let slot = slots
                .indexed()
                .find(|(_, slot)| slot.action == Some(work.action()))
                .map(|(at, _)| at);
            if let Some(slot) = slot {
                progress.order(slot, ActionTarget::None, &mut indexes.of(id, entity));
            }
        }
    }

    /// Spawns the rider a spawn put inside the container of `entity`, which the spawner spawned,
    /// then the riders of its payload, inside it, in their order, each of its team and its
    /// player, as it comes full (04-capabilities/interaction.md, A container may come full;
    /// 04-capabilities/interaction.md, A parachute is a flying container).
    pub(crate) fn fill(world: &mut World, entities: &[Entity]) {
        for &entity in entities {
            let Some(container_id) = world.get::<StableId>(entity).copied() else {
                continue;
            };
            let cargo = world.resource_mut::<Cargoes>().take(container_id);
            let Some(spec) = Self::spec(world, entity)
                .filter(|spec| cargo.is_some() || !spec.payload.is_empty())
            else {
                assert!(cargo.is_none(), "a spawn's rider rides a container");
                continue;
            };
            let spec = spec.clone();
            let cargo = cargo.map(|cargo| (cargo.unit_type, Some(cargo.rider)));
            let payload = spec
                .payload
                .iter()
                .flat_map(|each| (0..each.count).map(|_| (each.unit_type, None)));
            for (unit_type, id) in cargo.into_iter().chain(payload) {
                let id = id.unwrap_or_else(|| world.resource_mut::<IdAllocator>().allocate());
                Self::spawn_inside(world, entity, &spec, unit_type, id);
            }
            Self::holding(world, entity, true);
        }
    }

    /// Spawns the rider `id` of `unit_type` inside `container`, of its team and its player, as
    /// `doCreateReinforcements` puts a unit in its transport as it makes it
    /// (04-capabilities/interaction.md, A script spawns a rider inside); none for a container
    /// gone or dead.
    pub(crate) fn spawn_rider(
        world: &mut World,
        container: StableId,
        unit_type: UnitType,
        id: StableId,
    ) {
        let entity = world.resource::<EntityIndex>().get(container);
        let Some(entity) = entity.filter(|&entity| !world.entity(entity).contains::<Dead>()) else {
            return;
        };
        let Some(spec) = Self::spec(world, entity) else {
            return;
        };
        let spec = spec.clone();
        Self::spawn_inside(world, entity, &spec, unit_type, id);
        Self::holding(world, entity, true);
    }

    /// Spawns the rider `id` of `unit_type` inside the container of `entity`, whose entry is
    /// `spec`, of its team and its player, its sight and its fire as the container's tags give
    /// them.
    fn spawn_inside(
        world: &mut World,
        entity: Entity,
        spec: &EnterSpec,
        unit_type: UnitType,
        id: StableId,
    ) {
        let container = world.entity(entity);
        let container_id = *container.get::<StableId>().expect("a container has an id");
        let position = container
            .get::<Position>()
            .expect("a container stands")
            .get();
        let team = *container.get::<Team>().expect("a container has a team");
        let owner: Option<PlayerSlot> = container.get::<Owner>().map(|owner| owner.player_slot());
        let held = container
            .get::<UnitTags>()
            .map_or(TagSet::NONE, |held| held.tags);
        let size = world.resource::<ById<UnitType, RiderSize>>().get(unit_type);
        let room = spec.counts.room_of(size.map_or(1, |size| size.get()));
        let tags = world.resource::<TagBook>().own(unit_type);
        let parts = RiderParts {
            riding: Riding::new(container_id),
            team,
            fires: spec.rider_fires(tags, held),
            sees: spec.sight,
            works: spec.work_of(unit_type),
        };
        let at = SpawnAt {
            id,
            unit_type,
            side: Allegiance { team, owner },
            position,
            angle: Num::ZERO,
            variation: None,
        };
        parts.give(SpawnsInside(world, at));
        let mut riders = world.get_mut::<Riders>(entity).expect("a container");
        riders.take(at.id, room, spec.fire.points().len());
    }

    /// Puts `left`, a rider that left the container of `entity`, out at the center of the free
    /// cell nearest the container that its walker may stand in, else where the container stands,
    /// leaving through its team's units, and walking out of the container's body to its place of
    /// the container's `ExitBlock`, where it comes out in the body; or, of a container of an exit
    /// path open to its tags, at the free cell nearest the start of the next one in turn, faced as
    /// the container, walking to its end, as Zero Hour's `OpenContain::exitObjectViaDoor` puts it
    /// at `ExitStart` and walks it to `ExitEnd` (04-capabilities/interaction.md, A rider leaves by
    /// its container's exit path). Its entity, of a rider the match holds. A rider that worked
    /// inside ends its work at once, as Zero Hour's hacker packs nothing as it leaves a building
    /// (04-capabilities/interaction.md, A rider may work inside).
    fn put_out(world: &mut World, entity: Entity, left: LeftRider) -> Option<Entity> {
        let LeftRider { id: rider, inside } = left;
        let at = world
            .get::<Position>(entity)
            .expect("a container stands")
            .get();
        let unit = world.resource::<EntityIndex>().get(rider)?;
        let unit_type = *world.get::<UnitType>(unit).expect("a rider has a type");
        let facing = world.get::<Facing>(entity).copied();
        let tags = world.get::<UnitTags>(entity);
        let tags = tags.map_or(TagSet::NONE, |tags| tags.tags);
        let paths = Self::spec(world, entity).map_or(&[][..], |spec| &spec.exit_paths);
        let count = paths.len();
        let riders = world.get::<Riders>(entity).expect("a container");
        let path = riders.next_path(paths, tags).map(|at| (at, paths[at]));
        let path = path.map(|(at, path)| {
            let mut riders = world.get_mut::<Riders>(entity).expect("a container");
            riders.took_path(at, count);
            path
        });
        let bounds = world.resource::<MapBook>().bounds;
        let (position, way_out) = if let Some(path) = path {
            let frame = ContainerFrame::of(at, facing.as_ref());
            let [start, end] = [path.start, path.end].map(|point| frame.place(point));
            let position = Self::open_cell(world, unit_type, start).unwrap_or(start);
            (position, Some(bounds.ground_point([end.x, end.z], end)))
        } else {
            let position = Self::open_cell(world, unit_type, at).unwrap_or(at);
            let bound = world.get::<Body>(unit).map(|body| body.shape().bound());
            let way_out = bound
                .zip(ExitBlock::of(world, entity))
                .and_then(|(bound, block)| {
                    let place = block.place(position, bound, inside)?;
                    Some(bounds.ground_point(place, block.stands))
                });
            (position, way_out)
        };
        // A container that walks stands still for the rider it lets out, which passes through it
        // (04-capabilities/navigation.md, A container stands still for the riders it lets out).
        let container = world
            .get::<MoveStep>(entity)
            .and_then(|_| world.get::<StableId>(entity).copied());
        let mut out = world.entity_mut(unit);
        if let (Some(facing), Some(mut faces)) =
            (facing.filter(|_| path.is_some()), out.get_mut::<Facing>())
        {
            *faces = facing;
        }
        let worked = out.take::<WorkingRider>().is_some();
        out.remove::<(Riding, FiringRider, SeeingRider)>();
        *out.get_mut::<Position>().expect("a rider stands") = Position::from(position);
        // The deaths read no rider, so one whose life a drain took while it rode dies as it comes
        // out (04-capabilities/interaction.md, A rider dies as it comes out).
        if let Some(mut life) = out.get_mut::<Life>() {
            life.set_changed();
        }
        if let Some(mut leaving) = out.get_mut::<Leaving>() {
            Leaving::leave(&mut leaving, container);
        }
        if worked {
            ProgressDues::change(world, rider, unit, ActionProgress::end);
        }
        if let Some(to) = way_out {
            Walk::go_to(world, unit, Some(to));
        }
        Some(unit)
    }

    /// Lets every rider of the container of `entity` out at once, in their order, as a rider that
    /// comes takes their place (04-capabilities/interaction.md, A rider may change its container).
    pub(crate) fn give_way(world: &mut World, entity: Entity) {
        let riders = world
            .get_mut::<Riders>(entity)
            .expect("a container")
            .empty();
        let count = riders.len();
        for (at, rider) in riders.into_iter().enumerate() {
            let left = LeftRider {
                id: rider.id,
                inside: count - 1 - at,
            };
            Self::put_out(world, entity, left);
        }
    }

    /// The center of the cell nearest `near` that a walker of `unit_type` may stand in, as a
    /// teleport finds its cell; none in a match of no such search, or with no such cell.
    fn open_cell(world: &mut World, unit_type: UnitType, near: Vec3) -> Option<Vec3> {
        let &OpenCellRun(run) = world.get_resource::<OpenCellRun>()?;
        let ask = OpenCellAsk {
            unit_type,
            near,
            stand: OpenCellStand::Center,
        };
        world.run_system_with(run, ask).expect("the search runs")
    }

    /// Lets out up to `count` of the riders of the container of `entity` that `riders` selects by
    /// their tags, in the order they entered, each at once and its life taken whole, so it dies as
    /// it comes out, as Zero Hour's `GarrisonHitKillCount` kills a garrison's riders
    /// (04-capabilities/interaction.md, A hit may clear a container).
    pub(crate) fn clear(world: &mut World, entity: Entity, count: u32, riders: Filter) {
        let mut cleared = 0;
        while cleared < count {
            let index = world.resource::<EntityIndex>();
            let Some(held) = world.get::<Riders>(entity) else {
                return;
            };
            let selected = held.iter().map(|rider| rider.id).find(|&rider| {
                let tags = index
                    .get(rider)
                    .and_then(|rider| world.get::<UnitTags>(rider));
                riders.selects_tags(tags.map_or(TagSet::NONE, |tags| tags.tags))
            });
            let Some(rider) = selected else {
                break;
            };
            let mut held = world.get_mut::<Riders>(entity).expect("a container");
            held.drop_rider(rider);
            let inside = held.iter().len();
            if Self::put_out(world, entity, LeftRider { id: rider, inside }).is_some() {
                world.drain_life(rider);
            }
            cleared += 1;
        }
        if cleared > 0 {
            Self::emptied(world, entity);
        }
    }

    /// Takes the `holding` tag from the container of `entity` once its riders left, and gives a
    /// building back to the player and the team it had (04-capabilities/interaction.md, A building
    /// takes its riders' side).
    fn emptied(world: &mut World, entity: Entity) {
        let mut riders = world.get_mut::<Riders>(entity).expect("a container");
        if !riders.is_empty() {
            return;
        }
        let from = riders.give_back();
        Self::holding(world, entity, false);
        let Some(from) = from else {
            return;
        };
        world.change_side(entity, from.owner.map(Owner::new), from.team);
    }

    /// Gives the unit of `entity` the side of `side`, unless it holds it or is a container of
    /// `capture`, which takes its riders' side alone, as Zero Hour's capture of a garrison lets
    /// its riders out and leaves its side (04-capabilities/interaction.md, A capture is an effect).
    pub(crate) fn capture(world: &mut World, entity: Entity, side: Allegiance) {
        let unit = world.entity(entity);
        let held = Allegiance {
            team: *unit.get::<Team>().expect("a unit has a team"),
            owner: unit.get::<Owner>().map(|owner| owner.player_slot()),
        };
        let frees = Self::spec(world, entity).is_some_and(|spec| spec.capture);
        if held == side || frees {
            return;
        }
        world.change_side(entity, side.owner.map(Owner::new), side.team);
    }

    /// The observer of a container's riders called out as its sale starts, on the server, which
    /// keeps the exits' index: each leaves at its exit time (04-capabilities/interaction.md, A sold
    /// container lets its riders out), but a network container's while another of its player's
    /// network holds them, as Zero Hour's `TunnelContain::onSelling` lets them out of the last
    /// tunnel alone (04-capabilities/interaction.md, A network's fallen container passes its riders
    /// on).
    pub(crate) fn called_out(
        called: On<'_, '_, RidersCalledOut>,
        mut containers: Query<'_, '_, (&StableId, &UnitType, Option<&Owner>, &mut Riders)>,
        (members, specs): (NetworkUnits<'_, '_>, Res<'_, ById<UnitType, EnterSpec>>),
        dues: Option<ResMut<'_, DueIndex<Riders>>>,
        mut network: Local<'_, Network>,
    ) {
        let entity = called.entity;
        let Ok((&id, &unit_type, owner, mut riders)) = containers.get_mut(entity) else {
            return;
        };
        let networked = specs.get(unit_type).is_some_and(|spec| spec.network);
        if let Some(owner) = owner.filter(|_| networked) {
            network.gather(members, &specs, owner.player_slot());
            if network.first_but(&[entity]).is_some() {
                return;
            }
        }
        if let Some(mut dues) = dues.filter(|_| !riders.is_empty()) {
            riders.evacuate();
            UnitDues::new(&mut dues, id, entity).push(riders.exit_due());
        }
    }

    /// Interaction's leave callback, for the units of `entities` that leave the match, by a death
    /// or with none: a rider leaves its container's riders, and the riders still inside a container
    /// go with it, theirs with them, as Zero Hour's `OpenContain::onDelete` destroys them
    /// (04-capabilities/interaction.md, A sold container lets its riders out), but those a network
    /// container passes on. A change of owner moves no rider but a network container's, which
    /// it passes to its old player's network, or takes out with it as their last, as Zero Hour's
    /// capture of a tunnel takes it out of its old player's network
    /// (04-capabilities/interaction.md, A network's fallen container passes its riders on).
    pub(crate) fn leave(world: &mut World, entities: &[Entity], cause: LeaveCause) {
        let networks = |world: &World, entity: Entity| {
            world.get_entity(entity).is_ok()
                && Self::spec(world, entity).is_some_and(|spec| spec.network)
        };
        if cause != LeaveCause::Match {
            for &entity in entities {
                if networks(world, entity) && !Self::pass_on(world, entity, entities) {
                    Self::remove_riders(world, &[entity]);
                }
            }
            return;
        }
        for &entity in entities {
            let Ok(unit) = world.get_entity(entity) else {
                continue;
            };
            let (Some(&riding), Some(&rider)) = (unit.get::<Riding>(), unit.get::<StableId>())
            else {
                continue;
            };
            let Some(container) = world.entity_of(riding.container()) else {
                continue;
            };
            let mut riders = world.get_mut::<Riders>(container).expect("a container");
            if riders.drop_rider(rider) {
                Self::emptied(world, container);
                UnitDues::<Riders>::with(world, riding.container(), container, |world, dues| {
                    let riders = world.get::<Riders>(container).expect("a container");
                    dues.push(riders.exit_due());
                });
            }
        }
        for &container in entities {
            if networks(world, container) {
                Self::pass_on(world, container, entities);
            }
        }
        Self::remove_riders(world, entities);
    }

    /// Takes out of the match the riders of the containers of `containers`, then those of each
    /// rider among them that holds riders of its own, as Zero Hour's `OpenContain::onDelete`
    /// destroys them.
    fn remove_riders(world: &mut World, containers: &[Entity]) {
        // A unit rides in one container, so the list ends within the match's units, and it takes
        // no memory where no container holds a rider.
        let mut gone: Vec<Entity> = Vec::new();
        for &container in containers {
            Self::take_riders(world, container, &mut gone);
        }
        let mut walked = 0;
        while let Some(&container) = gone.get(walked) {
            Self::take_riders(world, container, &mut gone);
            walked += 1;
        }
        world.remove_units(&gone);
    }

    /// Empties the riders of `container`, when it is one that holds any, into `gone`.
    fn take_riders(world: &mut World, container: Entity, gone: &mut Vec<Entity>) {
        let Some(mut riders) = world.get_mut::<Riders>(container) else {
            return;
        };
        if riders.is_empty() {
            return;
        }
        let inside = riders.empty();
        let index = world.resource::<EntityIndex>();
        gone.extend(inside.iter().filter_map(|rider| index.get(rider.id)));
    }

    /// Marks each rider of a container whose tags changed, and whose fire waits for tags, as one
    /// that fires while the container's tags pass them, and takes the mark while they do not, as
    /// `PassengersFireUpgrade` lets the Helix's riders fire once it holds its bunker
    /// (04-capabilities/interaction.md, A rider's fire follows its container's tags).
    pub(crate) fn arm(
        containers: Retagged<'_, '_>,
        (specs, index): (Res<'_, ById<UnitType, EnterSpec>>, Res<'_, EntityIndex>),
        riders: Query<'_, '_, (Option<&UnitTags>, Has<FiringRider>), Allow<Disabled>>,
        mut commands: Commands<'_, '_>,
    ) {
        for (held, &unit_type, tags) in &containers {
            let Some(spec) = specs.get(unit_type).filter(|spec| spec.fire_when.is_some()) else {
                continue;
            };
            for rider in held.iter() {
                let Some((entity, (rider_tags, marked))) = index
                    .get(rider.id)
                    .and_then(|entity| Some((entity, riders.get(entity).ok()?)))
                else {
                    continue;
                };
                let own = rider_tags.map_or(TagSet::NONE, |tags| tags.tags);
                match (spec.rider_fires(own, tags.tags), marked) {
                    (true, false) => {
                        commands.entity(entity).insert(FiringRider);
                        commands.trigger(PassesResumed { entity });
                    }
                    (false, true) => {
                        commands.entity(entity).remove::<FiringRider>();
                    }
                    _ => {}
                }
            }
        }
    }

    /// Gives the container of `entity` the `holding` tag when `on`, else takes it.
    pub(crate) fn holding(world: &mut World, entity: Entity, on: bool) {
        if let Some(mut tags) = world.get_mut::<StatusTags>(entity) {
            let turned = tags.turned(Interaction::HOLDING, on);
            tags.set_if_neq(turned);
        }
    }

    /// The `enter` of the container of `entity`'s type.
    fn spec(world: &World, entity: Entity) -> Option<&EnterSpec> {
        let unit_type = world.get::<UnitType>(entity)?;
        world
            .resource::<ById<UnitType, EnterSpec>>()
            .get(*unit_type)
    }
}

/// The riders that work inside, with what `Containers::work` orders them by.
type WorkingRiders<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static StableId,
        &'static WorkingRider,
        &'static ActionSlots,
        &'static mut ActionProgress,
    ),
    (Allow<Disabled>, Without<Dead>),
>;

/// A rider that left its container, by its id, and the count of riders still inside as it left.
#[derive(Debug, Clone, Copy)]
struct LeftRider {
    id: StableId,
    inside: usize,
}

/// The places behind a container that its riders walk out to from where they come out in its
/// body, as a vehicle's riders come out under it: as many columns wide as the square root of its
/// capacity, rounded up, the places a rider's width apart, the first row touching its bound, so
/// each rider walks to a place of its own, as Zero Hour's `OpenContain::exitObjectViaDoor` walks
/// each rider to its own free place by its container's `ExitEnd`
/// (04-capabilities/interaction.md, A rider walks out of its container's body).
#[derive(Debug, Clone, Copy)]
struct ExitBlock {
    body: Body,
    stands: Vec3,
    way: [Num; 2],
    columns: u32,
}

impl ExitBlock {
    /// The block of the container of `entity`, by its body, its place, its facing and its spec's
    /// capacity; none for a container of no body.
    fn of(world: &World, entity: Entity) -> Option<Self> {
        let container = world.entity(entity);
        let body = *container.get::<Body>()?;
        let stands = (container.get::<Position>())
            .expect("a container stands")
            .get();
        let facing = (container.get::<Facing>().copied()).unwrap_or(Facing::of(Num::ZERO));
        let capacity = Containers::spec(world, entity).map_or(1, |spec| spec.capacity.max(1));
        let root = capacity.isqrt();
        let columns = if root * root < capacity {
            root + 1
        } else {
            root
        };
        Some(Self {
            body,
            stands,
            way: facing.way(),
            columns,
        })
    }

    /// The place, `[x, z]`, of a rider of the bound `rider` that came out at `at` with `inside`
    /// riders still in its container: the place of that count, by rows from the nearest, each row
    /// from its middle out to either side by turns, so the first to leave walks farthest and none
    /// walks through one that stands; none for a rider clear of the container's body there.
    fn place(self, at: Vec3, rider: Num, inside: usize) -> Option<[Num; 2]> {
        let shape = self.body.shape();
        shape.push_out(self.stands, at, rider)?;
        let place = u32::try_from(inside).expect("riders within a container's capacity");
        let (row, column) = (place / self.columns, place % self.columns);
        let side = i64::from(column.div_ceil(2)) * if column % 2 == 1 { 1 } else { -1 };
        let width = rider * Num::int(2);
        let back = shape.bound() + rider + width * i64::from(row);
        let across = width * side;
        let [x, z] = self.way;
        Some([
            self.stands.x - x * back - z * across,
            self.stands.z - z * back + x * across,
        ])
    }
}
