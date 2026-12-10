use campfire_capabilities::BookInput;
use campfire_mode::MapData;
use campfire_sim::MatchRate;
use campfire_units::HeightGrid;
use campfire_values::EngineTag;

use crate::mode_packages::mode_base::ModeBase;

/// What a mode's books are built from: what it is on any map, and its map. A load checks these
/// before it has the `ModePackages` they make, and a match builds its books of the same ones, so
/// both read one input.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ModeParts<'a> {
    pub(crate) base: &'a ModeBase,
    pub(crate) map: &'a MapData,
    /// The map's height grid, when it has one.
    pub(crate) heights: Option<&'a HeightGrid>,
}

impl<'a> ModeParts<'a> {
    /// What the mode's books are built from at `rate`.
    pub(crate) fn book_input(self, rate: MatchRate, engine_tags: &'a [EngineTag]) -> BookInput<'a> {
        let manifest = &self.base.manifest;
        BookInput {
            data: &self.base.data,
            map: self.map,
            heights: self.heights,
            teams: &manifest.teams,
            max_move_speed: manifest.max_move_speed,
            set: manifest.capabilities,
            engine_tags,
            packages: self.base.book_packages(),
            scripts: &self.base.scripts,
            script_uses: &self.base.uses,
            mode_scripts: self.base.listed().collect(),
            tick_rate: rate,
        }
    }
}
