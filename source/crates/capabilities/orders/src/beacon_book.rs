use std::num::NonZeroU8;

use bevy_ecs::resource::Resource;
use campfire_declarations::{Book, BookAt, BookCx, BookError, BookPlace, Section};
use campfire_values::{Named, TypeScope, UnitType, UnknownName};

use crate::mode_beacon_data::ModeBeaconData;

/// The mode's beacons, its `[beacons]` resolved; none for a mode of none, which refuses a
/// beacon (04-capabilities/control.md, Beacons). Package data, not state.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
#[component(immutable)]
pub(crate) struct BeaconBook(pub(crate) Option<BeaconRule>);

/// A player's beacon: its unit type, and the most a player holds at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BeaconRule {
    pub(crate) unit: UnitType,
    pub(crate) most: NonZeroU8,
}

impl Book for BeaconBook {
    const SCRIPTS_ONLY: bool = false;
}

impl BeaconBook {
    /// The mode's `[beacons]`, none for a mode of none; an error for a unit type the mode does not
    /// declare.
    pub(crate) fn build(cx: &BookCx<'_>) -> Result<Self, BookError> {
        let Some(data) = cx.mode_section::<ModeBeaconData>() else {
            return Ok(Self(None));
        };
        let unit = cx
            .type_named(TypeScope::Mode, data.unit.as_str())
            .ok_or_else(|| {
                let at = BookAt::mode(BookPlace::Section(ModeBeaconData::KEY));
                at.unknown(UnknownName::new(UnitType::NAMES, &data.unit))
            })?;
        Ok(Self(Some(BeaconRule {
            unit,
            most: data.most,
        })))
    }
}
