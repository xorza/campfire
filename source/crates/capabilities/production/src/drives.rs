use bevy_ecs::entity::Entity;
use bevy_ecs::observer::On;
use bevy_ecs::query::Without;
use bevy_ecs::system::{Commands, Query, Res};
use campfire_declarations::ById;
use campfire_math::Vec3;
use campfire_sim::{EntityIndex, Position, SimTick, StableId};
use campfire_units::{Dead, Lifespan, OrderKind, Tethered, UnitOrdered};
use campfire_values::{Block, UnitTags, UnitType};

use crate::drive_spec::DriveSpec;
use crate::driving::Driving;

/// The units their makers drive (04-capabilities/production.md, A tied unit may be driven).
#[derive(Debug)]
pub(crate) struct Drives;

impl Drives {
    /// The observer that gives each living unit tied to a unit of a drive that is moved the
    /// move's point, at its own height, as its goal, unless the moved unit's tags block casting,
    /// as `setSpecialPowerOverridableDestination` takes no click of a disabled building.
    pub(crate) fn ordered(
        ordered: On<'_, '_, UnitOrdered>,
        (tick, specs): (Res<'_, SimTick>, Res<'_, ById<UnitType, DriveSpec>>),
        makers: Query<'_, '_, (&StableId, &UnitType, Option<&UnitTags>)>,
        mut driven: Query<'_, '_, (&Tethered, &Position, &mut Driving), Without<Dead>>,
    ) {
        let OrderKind::Move { to } = ordered.order else {
            return;
        };
        let Ok((&maker, &unit_type, tags)) = makers.get(ordered.entity) else {
            return;
        };
        let Some(spec) = specs.get(unit_type) else {
            return;
        };
        if tags.is_some_and(|tags| tags.properties.blocks(Block::Cast)) {
            return;
        }
        let now = tick.start();
        let within = spec.fast.map(|fast| fast.within);
        for (tie, at, mut driving) in &mut driven {
            if tie.maker() == maker {
                let goal = Vec3::new(to.x, at.get().y, to.z);
                driving.moved(goal, now, within);
            }
        }
    }

    /// Steps each living unit its maker drives toward its goal, straight over whatever lies
    /// between, as the beam's target moves by its speed each frame; and ends within its drive's
    /// cut the timed life of one whose maker's tags block casting, giving it one if it has none,
    /// as `ParticleUplinkCannonUpdate` begins its beam's end at once under a disabling that
    /// stops it, so its beam travels and shrinks its last.
    pub(crate) fn drive(
        (tick, specs, index): (
            Res<'_, SimTick>,
            Res<'_, ById<UnitType, DriveSpec>>,
            Res<'_, EntityIndex>,
        ),
        makers: Query<'_, '_, (&UnitType, Option<&UnitTags>)>,
        mut driven: Query<
            '_,
            '_,
            (
                Entity,
                (&Tethered, &Driving),
                &mut Position,
                Option<&Lifespan>,
            ),
            Without<Dead>,
        >,
        mut commands: Commands<'_, '_>,
    ) {
        let now = tick.start();
        for (entity, (tie, driving), mut position, life) in &mut driven {
            // A unit whose maker is gone leaves or stands orphaned by its tie's pass.
            let Some((&unit_type, tags)) = index
                .get(tie.maker())
                .and_then(|maker| makers.get(maker).ok())
            else {
                continue;
            };
            let spec = specs
                .get(unit_type)
                .expect("a unit driven is tied to a maker of a drive");
            let blocked = tags.is_some_and(|tags| tags.properties.blocks(Block::Cast));
            if let Some(cut) = spec.cut.filter(|_| blocked) {
                let ends = now.after(cut);
                if life.is_none_or(|life| ends < life.ends()) {
                    commands.entity(entity).insert(Lifespan::until(ends));
                }
            }
            let at = position.get();
            let next = driving.step(spec, at, now);
            if next != at {
                *position = Position::from(next);
            }
        }
    }
}
