use std::num::NonZeroI64;

use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::query::{Has, Without};
use bevy_ecs::system::{Query, Res};
use campfire_declarations::ById;
use campfire_math::{Num, SinCos, Vec3};
use campfire_sim::{MatchRate, Position};
use campfire_units::{
    AccelStep, Dead, Destination, DriveSet, Facing, ForcedMove, MoveStep, OnWings, StatusTags,
    TurnStep,
};
use campfire_values::{Block, Motion, UnitTags, UnitType};

use crate::arrived_at::ArrivedAt;
use crate::flies_off::FliesOff;
use crate::flight_data::FlightData;
use crate::held_place::HeldPlace;
use crate::movement_model::MovementModel;
use crate::progress::Progress;
use crate::route::RouteMut;
use crate::turning::Turning;
use crate::zero_hour::zero_hour_drive::ZeroHourDrive;
use crate::zero_hour::zero_hour_mover::{Stance, Steer};

/// Navigation's winged fliers in the air, which never stand (04-capabilities/navigation.md, A jet
/// flies on wings).
#[derive(Debug)]
pub(crate) struct Wings;

/// The speed a winged flier flies at this tick: its own, toward its goal or along its facing, or
/// its least, round the place it holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pace {
    Top,
    Least,
}

/// The turn from a winged flier's bearing to the place it holds to the point of its circle it
/// flies toward, 157.5°, as Zero Hour's `maintainCurrentPositionWings` aims π − π/8 round.
const CIRCLE_AIM: Num = Num::from_bits(315 << (Num::FRAC_BITS - 1));

impl Wings {
    /// Flies each living flier on wings in the air, `on_wings`, after the walkers walk: it turns
    /// toward its goal at its turn step and moves along its facing, never standing. Its goal is its
    /// route's next waypoint, at its speed, which it passes within its circling radius, and past
    /// its last it has arrived, as a walker does, and holds that goal's place; with no destination,
    /// or one its tags stop, its goal is the point of its circle round the place it holds,
    /// `CIRCLE_AIM` round from its bearing to that place, at its least speed, its drive set's for a
    /// flier of a Zero Hour locomotor; with a route the planner has yet to give, it flies on along
    /// its facing. One that flies off flies on along its facing at its speed, with no walk, which
    /// the bounds' clamp after the moves stops at their edge (04-capabilities/airfields.md, A run
    /// flies straight and leaves past the map's bounds). A flier of a Zero Hour locomotor flies by
    /// it toward that goal and speed, gaining and losing speed by its forces and sliding through
    /// its turns, slowing to its least speed within its slow-down distance of its route's end
    /// (04-capabilities/navigation.md, Wings drive as Zero Hour's `WINGS`).
    #[expect(
        clippy::type_complexity,
        reason = "a system takes each part it reads and writes"
    )]
    pub(crate) fn fly(
        (rate, book, models): (
            Res<'_, MatchRate>,
            Res<'_, ById<UnitType, FlightData>>,
            Res<'_, ById<UnitType, MovementModel>>,
        ),
        mut fliers: Query<
            '_,
            '_,
            (
                (&UnitType, &mut Position, &mut Facing, &mut HeldPlace),
                (&mut Destination, RouteMut, &mut ArrivedAt, &mut Progress),
                (
                    &MoveStep,
                    Option<&TurnStep>,
                    Option<&AccelStep>,
                    Has<FliesOff>,
                ),
                (
                    Option<&StatusTags>,
                    Option<&UnitTags>,
                    Option<&mut ZeroHourDrive>,
                ),
            ),
            (Without<Dead>, Without<ForcedMove>),
        >,
    ) {
        let hz = Num::int(NonZeroI64::from(rate.hz()).get());
        for (
            (&unit_type, mut position, mut facing, mut held),
            (mut destination, mut route, mut arrived, mut progress),
            (step, turn, accel, flies_off),
            (status, tags, drive),
        ) in &mut fliers
        {
            if !OnWings::holds(status) {
                continue;
            }
            let flight = book
                .get(unit_type)
                .expect("a winged flier's type has its flight");
            let wings = flight.wings.expect("a winged flier's flight has its wings");
            let at = position.get();
            let blocked = tags
                .copied()
                .unwrap_or_default()
                .blocks(Motion::Own, Block::Move);
            let walks = destination.get().is_some() && !blocked && !flies_off;
            let (goal, pace) = match route.read().ahead().first() {
                _ if flies_off => (None, Pace::Top),
                Some(&waypoint) if walks => (Some(waypoint), Pace::Top),
                _ if walks && route.asked().is_some() => (None, Pace::Top),
                _ => (
                    Some(Self::circle_point(at, held.get(), wings.circling, *facing)),
                    Pace::Least,
                ),
            };
            let moved = if let (MovementModel::ZeroHour(mover), Some(mut drive)) =
                (MovementModel::of(&models, unit_type), drive)
            {
                let mover = mover.by(DriveSet::of(status));
                // Round its circle it flies at its set's least speed, as
                // `maintainCurrentPositionWings` drives at its current locomotor's `MinSpeed`.
                let speed = match pace {
                    Pace::Top => step.get(),
                    Pace::Least => mover.min_speed(),
                };
                // Its route's length left, none round its circle, where it slows to its least
                // speed, as `maintainCurrentPositionWings` drives at a goal 0 away.
                let on_path = match goal {
                    Some(_) if walks => Self::on_path(at, route.read().ahead()),
                    Some(_) => Num::ZERO,
                    None => Vec3::BOUND,
                };
                let steer = Steer {
                    speed,
                    top: step.get(),
                    turn: turn.map_or(Num::int(180), |turn| turn.get()),
                    accel: accel.map_or(speed, |accel| accel.get()),
                    goal: goal.unwrap_or(at),
                    on_path,
                };
                // A wing's mover turns straight, as `moveTowardsPositionWings` sets no turning, so
                // its unit's stays.
                let mut stance = Stance {
                    at,
                    facing: *facing,
                    turning: Turning::Straight,
                };
                let mut state = *drive;
                mover.fly(steer, goal.is_some(), &mut stance, &mut state);
                drive.set_if_neq(state);
                facing.set_if_neq(stance.facing);
                stance.at
            } else {
                let speed = match pace {
                    Pace::Top => step.get(),
                    Pace::Least => wings.least_speed / hz,
                };
                let way = goal.and_then(|goal| Facing::along([goal.x - at.x, goal.z - at.z]));
                if let Some(way) = way {
                    facing.set_if_neq(facing.toward(way, turn.copied()).facing);
                }
                let [x, z] = facing.way();
                Vec3::new(at.x + x * speed, at.y, at.z + z * speed)
            };
            position.set_if_neq(Position::from(moved));
            if !walks {
                continue;
            }
            ArrivedAt::set(&mut arrived, None);
            while let Some(&waypoint) = route.read().ahead().first() {
                if !moved.within_ground(waypoint, wings.circling) {
                    break;
                }
                route.advance();
                progress.restart();
            }
            let end = route.end_walk(&mut destination, &mut arrived, &mut progress);
            if let Some(goal) = end.and_then(|end| end.goal) {
                held.set_if_neq(HeldPlace::new(goal));
            }
        }
    }

    /// The meters along `ahead`'s waypoints from `at` to the last, on the ground plane.
    fn on_path(at: Vec3, ahead: &[Vec3]) -> Num {
        let first = ahead
            .first()
            .map_or(Num::ZERO, |next| at.ground().distance(next.ground()));
        ahead.windows(2).fold(first, |length, leg| {
            length + leg[0].ground().distance(leg[1].ground())
        })
    }

    /// The point a winged flier at `at` flies toward to circle `center` at `radius`: the point of
    /// that circle `CIRCLE_AIM` round from its bearing to the center, its facing's for a flier
    /// right over it.
    fn circle_point(at: Vec3, center: Vec3, radius: Num, facing: Facing) -> Vec3 {
        let bearing = Facing::along([center.x - at.x, center.z - at.z]).unwrap_or(facing);
        let aim = SinCos::of_degrees(bearing.degrees() + CIRCLE_AIM);
        Vec3::new(
            center.x + aim.cos * radius,
            at.y,
            center.z - aim.sin * radius,
        )
    }
}
