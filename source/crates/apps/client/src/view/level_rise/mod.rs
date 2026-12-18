use bevy::camera::visibility::Visibility;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::message::{Message, MessageWriter};
use bevy::ecs::query::{Allow, Changed, Has};
use bevy::ecs::system::Query;
use bevy::math::Vec3;
use bevy::transform::components::GlobalTransform;
use campfire_sim::Unpredicted;
use campfire_stats::Level;
use campfire_units::Dead;

use crate::view::drawing::Drawing;
use crate::view::ghost::Ghost;

/// A unit the player sees whose level rose: the unit, and where its drawing stood as it rose
/// (02-engine-core.md, A level's rise shows over its unit).
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub(crate) struct LevelRise {
    pub(crate) unit: Entity,
    pub(crate) at: Vec3,
}

/// On a unit, the level the client last saw it at, none before its first sight; required by its
/// level, so a unit spawns with it.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SeenLevel(Option<Level>);

/// The units whose level changed: each one's level, the level the client last saw it at, its
/// drawing, and whether it is dead.
type ChangedLevels<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static Level,
        &'static mut SeenLevel,
        Option<&'static Drawing>,
        Has<Dead>,
    ),
    (Changed<Level>, Allow<Unpredicted>),
>;

/// What a rise reads of a unit's drawing: where its root stands, whether it is hidden, and
/// whether it is a ghost in the fog.
type Roots<'w, 's> = Query<'w, 's, (&'static GlobalTransform, &'static Visibility, Has<Ghost>)>;

impl LevelRise {
    /// Tells of each unit whose level rose past the one the client last saw it at, while it lives
    /// and its drawing shows outside the fog, as `Object::onVeterancyLevelChanged` gives its
    /// feedback for a rise of a living object the local player sees; the level a unit first
    /// shows, as it is made or seen, and a fall, tell of none.
    pub(crate) fn see(
        mut units: ChangedLevels<'_, '_>,
        roots: Roots<'_, '_>,
        mut rises: MessageWriter<'_, Self>,
    ) {
        for (unit, &level, mut seen, drawing, dead) in &mut units {
            let rose = seen.0.is_some_and(|seen| level > seen);
            seen.0 = Some(level);
            if !rose || dead {
                continue;
            }
            let Some(root) = drawing.and_then(|drawing| roots.get(drawing.root()).ok()) else {
                continue;
            };
            let (place, &visibility, ghost) = root;
            if visibility != Visibility::Hidden && !ghost {
                rises.write(Self {
                    unit,
                    at: place.translation(),
                });
            }
        }
    }
}

#[cfg(test)]
mod tests;
