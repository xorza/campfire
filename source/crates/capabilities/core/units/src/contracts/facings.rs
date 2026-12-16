use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::system::{Query, Res, ResMut};
use campfire_declarations::ById;
use campfire_sim::Position;
use campfire_values::UnitType;

use crate::bodies::facing::Facing;
use crate::bodies::turn_step::TurnStep;
use crate::contracts::destination::Destination;
use crate::contracts::face_goals::FaceGoals;
use crate::contracts::turn_pivot::TurnPivot;
use crate::kind::entity_filters::Acting;

/// The system of the units' facings.
#[derive(Debug)]
pub(crate) struct Facings;

impl Facings {
    /// Turns each unit asked to face a way this tick toward it, by its turn step, or at once with
    /// none, about its type's pivot, which moves its center, or about its center with none, as Zero
    /// Hour's locomotor turns to its goal angle (04-capabilities/combat.md, An attacker turns to
    /// aim about its pivot), a rider that fires from its container among them; a unit that walks,
    /// which its walk turns, and one gone since it was asked, are passed.
    pub(crate) fn face(
        (mut goals, pivots): (
            ResMut<'_, FaceGoals>,
            Option<Res<'_, ById<UnitType, TurnPivot>>>,
        ),
        mut units: Query<
            '_,
            '_,
            (
                (&UnitType, &mut Facing, &mut Position),
                (Option<&TurnStep>, Option<&Destination>),
            ),
            Acting,
        >,
    ) {
        for goal in goals.drain() {
            let Ok(((&unit_type, mut facing, mut position), (step, destination))) =
                units.get_mut(goal.unit)
            else {
                continue;
            };
            if destination.is_some_and(|walk| walk.get().is_some()) {
                continue;
            }
            let turned = facing.toward(goal.way, step.copied()).facing;
            if let Some(pivot) = pivots.as_ref().and_then(|pivots| pivots.get(unit_type)) {
                let at = pivot.turned(position.get(), *facing, turned);
                position.set_if_neq(Position::from(at));
            }
            facing.set_if_neq(turned);
        }
    }
}
