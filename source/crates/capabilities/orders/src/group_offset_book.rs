use bevy_ecs::resource::Resource;
use campfire_declarations::{Book, BookCx, BookError};

use crate::mode_group_offset_data::ModeGroupOffsetData;

/// The radii a unit of a group's move or waypoint keeps of its offset at most, the mode's
/// `[group_offset]`; none for a mode of none, whose units keep their whole offsets
/// (04-capabilities/navigation.md, A group's offset reaches a few of its unit's radii). Package
/// data, not state.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
#[component(immutable)]
pub struct GroupOffsetBook(pub(crate) Option<u8>);

impl Book for GroupOffsetBook {
    const SCRIPTS_ONLY: bool = false;
}

impl GroupOffsetBook {
    /// The mode's `[group_offset]`, none for a mode of none.
    pub fn build(cx: &BookCx<'_>) -> Result<Self, BookError> {
        Ok(Self(
            cx.mode_section::<ModeGroupOffsetData>()
                .map(|data| data.radii),
        ))
    }
}
