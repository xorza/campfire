use campfire_common::DeclaredName;
use campfire_declarations::{Section, SectionTable};
use campfire_script::{ApiVersion, Status};
use campfire_script::{DataSection, DataTable};
use serde::Deserialize;

use crate::crossing::Crossing;
use crate::deck_layer_data::DeckLayerData;
use crate::landing_data::LandingData;
use crate::moves::Moves;
use crate::room_data::RoomData;

/// The mode's `[navigation]` section: the layers bodies move on, the first the default, the
/// surfaces walkers move on, the first the ground of every cell no wall of a surface covers, the
/// tags of the markers its units spawn at, which the map's load checks a walker can stand on,
/// which units a walker may move, whether walkers that step pass those that step another way, the
/// layers whose bodies pass through each other, and how a flier finds the point it lands at, the
/// layer its decks lie on, if any, and how wide a walker's room is, by its radius unless it names
/// rooms of whole cells. A mode that names no layer has one, with no name, and one that names no
/// surface has one.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModeNavigationData {
    #[serde(default)]
    pub layers: Vec<DeclaredName>,
    #[serde(default)]
    pub surfaces: Vec<DeclaredName>,
    #[serde(default)]
    pub spawn_tags: Vec<DeclaredName>,
    #[serde(default)]
    pub moves: Moves,
    #[serde(default)]
    pub crossing: Crossing,
    #[serde(default)]
    pub passing: Vec<DeclaredName>,
    #[serde(default)]
    pub landing: LandingData,
    #[serde(default)]
    pub deck: Option<DeckLayerData>,
    #[serde(default)]
    pub room: Option<RoomData>,
}

impl DataSection for ModeNavigationData {
    const TABLE: DataTable = DataTable::new("The mode's `[navigation]`");
}

impl Section for ModeNavigationData {
    const TABLE: SectionTable = SectionTable::Mode;
    const KEY: &'static str = "navigation";
    const STATUS: Status = Status::Runs(ApiVersion::FIRST);
}
