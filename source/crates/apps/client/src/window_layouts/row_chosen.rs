use bevy::ecs::entity::Entity;
use bevy::ecs::event::EntityEvent;

/// The player chose the row at `place` among the rows of the list box or combo box whose window is
/// `entity`, another than the one chosen before (02-engine-core.md, A list's rows are its
/// screen's).
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RowChosen {
    pub(crate) entity: Entity,
    pub(crate) place: usize,
}
