use bevy_ecs::resource::Resource;
use campfire_declarations::{Book, BookCx, BookError};
use campfire_names::MatchNames;

use crate::mode_scatter_data::ModeScatterData;

/// The radii a scatter steps each unit by, the mode's `[scatter]`; none for a mode of none, which
/// refuses a scatter (04-capabilities/control.md, Scatter steps each unit away from the group's
/// center). Package data, not state.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
#[component(immutable)]
pub struct ScatterBook(pub(crate) Option<u8>);

impl Book for ScatterBook {
    const SCRIPTS_ONLY: bool = false;

    fn share(&self, _: &mut MatchNames) {}
}

impl ScatterBook {
    /// The mode's `[scatter]`, none for a mode of none.
    pub fn build(cx: &BookCx<'_>) -> Result<Self, BookError> {
        Ok(Self(
            cx.mode_section::<ModeScatterData>().map(|data| data.radii),
        ))
    }
}
