use bevy::ecs::entity::Entity;
use bevy::ecs::event::EntityEvent;

/// The player double-clicked a row of the list box or combo box whose window is `entity`, which
/// its first click chose, as a screen takes a choice at once (02-engine-core.md, A list's rows are
/// its screen's).
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RowTaken {
    pub(crate) entity: Entity,
}
