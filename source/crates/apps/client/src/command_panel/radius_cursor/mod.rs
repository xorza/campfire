use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::query::{Allow, With};
use bevy::ecs::system::{Commands, Query, Res, Single};
use campfire_declarations::ById;
use campfire_orders::GuardBook;
use campfire_sim::{EntityIndex, Unpredicted};
use campfire_values::UnitType;
use campfire_vision::Watch;

use crate::command_panel::aimed_command::{AimedCommand, PointCommand};
use crate::pointer::Pointer;
use crate::selection::Selection;
use crate::view::float_num::FloatNum;
use crate::view::ground_decals::{GroundDecals, ShownDecal, SizedLook};

/// The decal that follows the ground point under the cursor while the player aims a cast at a
/// point whose action's look gives its cursor, or a guard, as `InGameUI::handleRadiusCursor`
/// moves the original's radius decal (02-engine-core.md, An aimed action shows its radius).
#[derive(Component, Debug)]
pub(super) struct RadiusCursor;

/// What a guard's cursor reads: the selection, its units' types, each type's watch, and the
/// mode's guard.
type GuardReads<'w, 's> = (
    Res<'w, Selection>,
    Res<'w, EntityIndex>,
    Query<'w, 's, &'static UnitType, Allow<Unpredicted>>,
    Option<Res<'w, ById<UnitType, Watch>>>,
    Option<Res<'w, GuardBook>>,
);

impl RadiusCursor {
    /// Spawns, hidden until it follows the cursor, the decal of the cast or the guard `aiming`
    /// aims in place of any of the aim before, as the aim starts or changes: a cast's of its
    /// action's look, and a guard's of the HUD's, of the radius the mode's guard holds about the
    /// first unit of the selection, as `InGameUI::setRadiusCursor` sizes `RADIUSCURSOR_GUARD_AREA`
    /// by its first drawable's `getStdGuardRange`; none for another command, an action whose look
    /// gives no cursor, a HUD of no guard's decal, a mode of no guard, or a selection of no unit
    /// of a watch.
    pub(super) fn show(
        (aiming, decals): (Res<'_, AimedCommand>, Option<Res<'_, GroundDecals>>),
        guards: GuardReads<'_, '_>,
        cursors: Query<'_, '_, Entity, With<Self>>,
        mut commands: Commands<'_, '_>,
    ) {
        Self::hide(cursors, commands.reborrow());
        let Some(decals) = decals else {
            return;
        };
        let sized = match *aiming {
            AimedCommand::Point(PointCommand::Cast { action, .. }) => decals.cursor(action),
            AimedCommand::Point(PointCommand::Guard(_)) => decals
                .guard()
                .zip(Self::guard_radius(guards))
                .map(|(look, radius)| SizedLook { look, radius }),
            _ => None,
        };
        if let Some(sized) = sized {
            commands.spawn((Self, ShownDecal { sized, at: None }));
        }
    }

    /// The radius of a guard of the selection's first unit, its type's watch times the mode's
    /// guard's inner ratio; none of no unit, no watch or no guard.
    fn guard_radius((selection, index, types, watches, book): GuardReads<'_, '_>) -> Option<f32> {
        let unit = index.get(*selection.get().first()?)?;
        let watch = watches?.get(*types.get(unit).ok()?).copied()?;
        let range = book?.inner_range(watch.range())?;
        Some(range.get().float())
    }

    /// Lays the decal about the ground point under the cursor, and shows none while the cursor
    /// is off the ground or over the UI.
    pub(super) fn follow(
        pointer: Pointer<'_, '_>,
        cursor: Single<'_, '_, &mut ShownDecal, With<Self>>,
    ) {
        let at = pointer.ground().filter(|_| !pointer.is_over_ui());
        let mut shown = cursor.into_inner();
        if shown.at != at {
            shown.at = at;
        }
    }

    /// Takes the decal away as the aim ends.
    pub(super) fn hide(cursors: Query<'_, '_, Entity, With<Self>>, mut commands: Commands<'_, '_>) {
        for cursor in &cursors {
            commands.entity(cursor).despawn();
        }
    }
}

#[cfg(test)]
mod tests;
