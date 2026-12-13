use bevy_ecs::entity::Entity;
use bevy_ecs::query::Without;
use bevy_ecs::system::{Commands, Query, Res};
use campfire_actions::{ActionProgress, AttackAim};
use campfire_geometry::{Placed, Shape};
use campfire_sim::{EntityIndex, Position};
use campfire_units::{Dead, Disguise, MapBook};

/// The pass that ends a disguise as its unit nears its target.
#[derive(Debug)]
pub struct Disguises;

impl Disguises {
    /// Ends the disguise of each living unit whose attack target, a unit, stands within its
    /// `reveal_range` of it, from place to place in the map's metric, as Zero Hour's
    /// `RevealDistanceFromTarget` measures from centre to centre (04-capabilities/vision.md, A
    /// disguise is a look and a pass).
    pub(crate) fn reveal(
        (index, map): (Res<'_, EntityIndex>, Res<'_, MapBook>),
        units: Query<'_, '_, (Entity, &Disguise, &Position, &ActionProgress), Without<Dead>>,
        places: Query<'_, '_, &Position>,
        mut commands: Commands<'_, '_>,
    ) {
        let metric = map.metric();
        for (entity, disguise, position, progress) in &units {
            let Some(range) = disguise.reveal_range else {
                continue;
            };
            let target = progress.attack_target().and_then(AttackAim::unit);
            let at = target.and_then(|target| places.get(index.get(target)?).ok());
            let point = |position: &Position| Placed::new(position.get(), Shape::POINT);
            if at.is_some_and(|at| metric.reaches(point(position), range, point(at))) {
                commands.entity(entity).remove::<Disguise>();
            }
        }
    }
}
