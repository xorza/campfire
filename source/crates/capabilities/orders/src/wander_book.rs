use bevy_ecs::resource::Resource;
use campfire_declarations::{Book, BookCx, BookError};

use crate::mode_wander_data::ModeWanderData;
use crate::wander_data::WanderData;

/// The mode's `[wander]`: how far an ordered wanderer walks from the place it wanders about; none
/// for a mode of none, whose wander orders are dropped (04-capabilities/control.md, A wander may
/// be ordered about a place). Package data, not state.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
#[component(immutable)]
pub struct WanderBook(pub(crate) Option<WanderData>);

impl Book for WanderBook {
    const SCRIPTS_ONLY: bool = false;
}

impl WanderBook {
    /// The mode's `[wander]`, none for a mode of none.
    pub fn build(cx: &BookCx<'_>) -> Result<Self, BookError> {
        let ranges = cx.mode_section::<ModeWanderData>();
        Ok(Self(
            ranges.map(|&ModeWanderData { x, z }| WanderData { x, z }),
        ))
    }
}
