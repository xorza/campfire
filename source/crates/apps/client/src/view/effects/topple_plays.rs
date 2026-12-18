use bevy::app::{App, Plugin, Update};
use bevy::ecs::lifecycle::RemovedComponents;
use bevy::ecs::query::{Added, Allow, Or};
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::time::Time;
use campfire_navigation::Toppled;
use campfire_sim::{MatchRate, Unpredicted};
use campfire_values::UnitType;

use crate::view::drawing::Drawing;
use crate::view::dying::DyingDrawing;
use crate::view::effects::EffectSystems;
use crate::view::effects::effect_plays::EffectPlays;
use crate::view::float_num::FloatNum;
use crate::view::view_clock::ViewClock;

/// A unit felled, or drawn felled, since the last frame: its fall, its type and its drawing.
type Felled = (&'static Toppled, &'static UnitType, &'static Drawing);

/// Which units were felled, or drawn felled, since the last frame, the received ones among them.
type FelledNow = (Or<(Added<Toppled>, Added<Drawing>)>, Allow<Unpredicted>);

/// Navigation's part of the effects: the fall of a felled unit's drawing, so the effects name no
/// part of navigation's (02-engine-core.md, The client's part of a capability is its own
/// module).
#[derive(Debug)]
pub(crate) struct TopplePlaysPlugin;

impl Plugin for TopplePlaysPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, Self::fell.in_set(EffectSystems::Play));
    }
}

impl TopplePlaysPlugin {
    /// Fells the drawing of each unit felled since the last frame whose type's look falls, or drawn
    /// since felled, as one that enters the client's sight, from now, away from its feller at the
    /// speed of its feller's move step at the match's rate; and stands again the drawing of a unit
    /// whose fall a rollback took back (02-engine-core.md, A dying look may sink, collapse or
    /// fall).
    fn fell(
        (plays, time, rate): (
            Res<'_, EffectPlays>,
            Res<'_, Time<ViewClock>>,
            Res<'_, MatchRate>,
        ),
        felled: Query<'_, '_, Felled, FelledNow>,
        (mut stood, units): (
            RemovedComponents<'_, '_, Toppled>,
            Query<'_, '_, &Drawing, Allow<Unpredicted>>,
        ),
        mut commands: Commands<'_, '_>,
    ) {
        for unit in stood.read() {
            if let Ok(drawing) = units.get(unit) {
                commands.entity(drawing.root()).try_remove::<DyingDrawing>();
            }
        }
        let hz = f64::from(rate.hz().get());
        for (toppled, &unit_type, drawing) in &felled {
            let topple = plays.of_type(unit_type).and_then(|plays| plays.topple);
            let Some(topple) = topple else {
                continue;
            };
            #[expect(
                clippy::cast_possible_truncation,
                reason = "a drawn speed needs no more than an f32"
            )]
            let speed = (f64::from(toppled.step.get().float()) * hz) as f32;
            let yaw = toppled.away.degrees().float().to_radians();
            let root = drawing.root();
            let dying = topple.start(root, time.elapsed(), speed, yaw);
            commands.entity(root).try_insert(dying);
        }
    }
}
