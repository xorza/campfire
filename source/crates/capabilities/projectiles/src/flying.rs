use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::entity::Entity;
use bevy_ecs::observer::On;
use bevy_ecs::query::{Has, With, Without};
use bevy_ecs::system::{Local, ParamSet, Query, Res, ResMut};
use campfire_actions::Targets;
use campfire_declarations::ById;
use campfire_deliveries::DeliveryQueue;
use campfire_math::Num;
use campfire_sim::{Keyed, Ordered, Position, StableId};
use campfire_units::{BodyUnit, Dead, Died, Life, Owner, Teleported, UnitsNear};
use campfire_values::{Team, UnitType};

use crate::decoyed::Decoyed;
use crate::flight_state::FlightState;
use crate::flights::{AimOffsets, Aloft, TickFlights};
use crate::homers::Homers;
use crate::projectile::{Flight, Projectile};
use crate::projectile_spec::ProjectileSpec;
use crate::struck_units::StruckUnits;

/// What the flight pass reads: the targets, and each living projectile with its place as the
/// pass started.
type FlightReads<'w, 's> = (
    Targets<'w, 's>,
    Query<
        'w,
        's,
        (
            Entity,
            &'static StableId,
            &'static Position,
            &'static Projectile,
            &'static mut FlightState,
            &'static UnitType,
            (&'static Team, Option<&'static Owner>, &'static Decoyed),
            Has<Life>,
        ),
        Flown,
    >,
);

/// The projectiles the flight pass moves: every one that has not died.
type Flown = (With<Projectile>, Without<BodyUnit>, Without<Dead>);

/// The flight of the projectiles, a step each tick, and what their hits and ends do.
#[derive(Debug)]
pub struct Flying;

impl Flying {
    /// Makes each projectile that homes on the unit `teleported` names lose it.
    pub(super) fn lose_teleported(
        teleported: On<'_, '_, Teleported>,
        homers: Res<'_, Homers>,
        mut states: Query<'_, '_, &mut FlightState>,
    ) {
        Self::lose(teleported.id, &homers, &mut states);
    }

    /// Makes each projectile that homes on the unit `died` names lose it.
    pub(super) fn lose_died(
        died: On<'_, '_, Died>,
        homers: Res<'_, Homers>,
        mut states: Query<'_, '_, &mut FlightState>,
    ) {
        Self::lose(died.id, &homers, &mut states);
    }

    fn lose(id: StableId, homers: &Homers, states: &mut Query<'_, '_, &mut FlightState>) {
        for projectile in homers.of(id) {
            states
                .get_mut(projectile)
                .expect("a projectile flies as it has a projectile's part")
                .lose_target();
        }
    }

    /// Flies each living projectile a step, in the order of their stable ids, as
    /// `TickFlights::fly` says, each reading its target's place as the pass started, and writes
    /// their new places after the pass (04-capabilities/actions.md, A projectile of life
    /// flies by the places its pass started with). Its hits and its end join the tick's
    /// deliveries, which combat answers for an attack's and whose hooks run for an action's, and
    /// an ended projectile despawns after them, but for a fall of life, whose end takes its life
    /// whole, so it dies at the tick's deaths and its death actions run, as Zero Hour's
    /// `HeightDieUpdate` kills its bomb (04-capabilities/actions.md, A fall's end kills a bomb of
    /// life). A line's hits are kept while it flies, and a cast's, for a type that strikes a unit
    /// once a cast, while any of its projectiles flies.
    pub(super) fn fly(
        mut set: ParamSet<
            '_,
            '_,
            (
                FlightReads<'_, '_>,
                Query<'_, '_, &mut Position, Flown>,
                Query<'_, '_, &mut Life, Flown>,
            ),
        >,
        specs: Res<'_, ById<UnitType, ProjectileSpec>>,
        (mut deliveries, mut struck): (ResMut<'_, DeliveryQueue>, ResMut<'_, StruckUnits>),
        (mut order, mut met, mut flying, mut moved, mut fallen): (
            Local<'_, Ordered>,
            Local<'_, Vec<(Num, StableId)>>,
            Local<'_, Vec<StableId>>,
            Local<'_, Vec<(Entity, Position)>>,
            Local<'_, Vec<Entity>>,
        ),
        near: UnitsNear<'_>,
        offsets: AimOffsets<'_, '_>,
    ) {
        flying.clear();
        moved.clear();
        fallen.clear();
        let (targets, mut projectiles) = set.p0();
        // Only a line and a curve meet the units near.
        let meet = projectiles.iter().any(|(.., projectile, _, _, _, _)| {
            !matches!(projectile.flight(), Flight::Homing { .. })
        });
        let grid = meet.then(|| near.current());
        let mut flights = TickFlights {
            deliveries: &mut deliveries,
            struck: struck.reborrow(),
            grid,
            offsets: &offsets,
            met: &mut met,
        };
        let aloft = projectiles
            .iter()
            .map(|(entity, &id, ..)| Keyed { id, entity });
        for &Keyed { id, entity } in order.sort(aloft) {
            let (_, _, &started, projectile, mut state, &unit_type, (&team, owner, decoyed), lives) =
                projectiles
                    .get_mut(entity)
                    .expect("a projectile in the order");
            let falls = matches!(projectile.flight(), Flight::Fall { .. });
            let mut position = started;
            let aloft = Aloft {
                id,
                team,
                owner: owner.map(|owner| owner.player_slot()),
                spec: specs
                    .get(unit_type)
                    .expect("a projectile's type has a spec"),
                position: &mut position,
                projectile,
                harmless: decoyed.turned(),
            };
            let by = aloft.strikes_by();
            if flights.fly(&targets, aloft, &mut state) {
                if falls && lives {
                    fallen.push(entity);
                } else {
                    flights.deliveries.end(entity);
                }
            } else {
                flying.push(by);
            }
            if position != started {
                moved.push((entity, position));
            }
        }
        flying.sort_unstable();
        flying.dedup();
        // A tick that forgets no hit leaves the resource as it was, unchanged for the state copy.
        if flights.struck.bypass_change_detection().keep(&flying) {
            flights.struck.set_changed();
        }
        let mut positions = set.p1();
        for &(entity, position) in &*moved {
            *positions
                .get_mut(entity)
                .expect("a projectile that flew keeps its place") = position;
        }
        let mut lives = set.p2();
        for &entity in &*fallen {
            let mut life = lives
                .get_mut(entity)
                .expect("a fall of life keeps its life");
            let whole = life.current();
            life.take(whole);
        }
    }
}
