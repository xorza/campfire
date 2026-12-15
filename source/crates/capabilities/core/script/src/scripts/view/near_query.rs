use campfire_math::Distance;
use campfire_names::Filter;
use campfire_values::Team;

/// What a search of the view's targets about a unit asks: those that `radius` from the edge of
/// its body reaches in the map's metric, as a weapon's range does, and that `filter` selects
/// relative to `team`.
#[derive(Debug, Clone, Copy)]
pub struct NearQuery<'a> {
    pub team: Team,
    pub radius: Distance,
    pub filter: &'a Filter,
}
