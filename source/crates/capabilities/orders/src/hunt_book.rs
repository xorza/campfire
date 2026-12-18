use bevy_ecs::resource::Resource;
use campfire_common::Ticks;
use campfire_declarations::{Book, BookAt, BookCx, BookError, BookPlace, Section};
use campfire_values::TimeTooLarge;

use crate::mode_hunt_data::ModeHuntData;

/// The mode's `[hunt]`: how often a hunting unit with no target seeks one, at least each tick;
/// none for a mode of no hunt, whose hunt orders are dropped (04-capabilities/control.md, A hunt
/// seeks the nearest enemy anywhere). Package data, not state.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
#[component(immutable)]
pub struct HuntBook(pub(crate) Option<Ticks>);

impl Book for HuntBook {
    const SCRIPTS_ONLY: bool = false;
}

impl HuntBook {
    /// The mode's `[hunt]`; an error for a time too long to count. A time below a tick seeks each
    /// tick.
    pub fn build(cx: &BookCx<'_>) -> Result<Self, BookError> {
        let Some(data) = cx.mode_section::<ModeHuntData>() else {
            return Ok(Self(None));
        };
        let scan = cx.rate().duration(data.scan_ms).ok_or_else(|| {
            BookAt::mode(BookPlace::Section(ModeHuntData::KEY)).rule(TimeTooLarge)
        })?;
        Ok(Self(Some(scan.max(Ticks::ONE))))
    }
}
