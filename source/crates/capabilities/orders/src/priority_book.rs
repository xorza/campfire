use bevy_ecs::resource::Resource;
use campfire_declarations::{Book, BookCx, BookError};
use campfire_math::Num;

use crate::mode_priority_data::ModePriorityData;

/// The distance that takes a point off a target's priority, the mode's `[target_priority]`; none
/// for a mode of none, whose priorities stand at every distance (04-capabilities/control.md, A
/// unit may rank its targets by a set of priorities). Package data, not state.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
#[component(immutable)]
pub struct PriorityBook(pub(crate) Option<Num>);

impl Book for PriorityBook {
    const SCRIPTS_ONLY: bool = false;
}

impl PriorityBook {
    /// The mode's `[target_priority]`, none for a mode of none.
    pub fn build(cx: &BookCx<'_>) -> Result<Self, BookError> {
        Ok(Self(
            cx.mode_section::<ModePriorityData>().map(|data| data.step),
        ))
    }
}
