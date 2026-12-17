use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::{Commands, Query};
use bevy::picking::Pickable;
use bevy::ui::{BackgroundGradient, ConicGradient, Gradient, Node, PositionType, UiPosition, Val};

use crate::command_panel::button;

/// The clock over a button, which darkens what remains of its work or its cooldown, as Zero
/// Hour's `drawRemainingRectClock` darkens it (02-engine-core.md, A button's clock shows what
/// remains).
#[derive(Debug)]
pub(super) struct ButtonClock;

impl ButtonClock {
    /// Spawns the clock over `cell`, all clear, passing the pointer; its node.
    pub(super) fn spawn(commands: &mut Commands<'_, '_>, cell: Entity, color: Color) -> Entity {
        let over = Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            top: Val::Px(0.0),
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            ..Node::default()
        };
        let stops = button::clock_stops(None, color);
        let clock = ConicGradient::new(UiPosition::CENTER, stops.into());
        let clock = BackgroundGradient::from(clock);
        commands
            .spawn((over, clock, Pickable::IGNORE, ChildOf(cell)))
            .id()
    }

    /// Sets the clock `clock` to `percent` done in `color`, none for all clear, writing it only
    /// when it changes.
    pub(super) fn set(
        clocks: &mut Query<'_, '_, &mut BackgroundGradient>,
        clock: Entity,
        percent: Option<u64>,
        color: Color,
    ) {
        let stops = button::clock_stops(percent, color);
        if let Ok(mut clock) = clocks.get_mut(clock)
            && let Some(Gradient::Conic(conic)) = clock.0.first()
            && conic.stops != stops
            && let Some(Gradient::Conic(conic)) = clock.0.first_mut()
        {
            conic.stops.copy_from_slice(&stops);
        }
    }
}
