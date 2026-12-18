use campfire_values::Team;

/// A player the map declares, its team resolved: what its session plays in the player slot of
/// its place, and the name the map's own format gives it (campaign.md, A map declares its
/// players).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapPlayer {
    pub name: Box<str>,
    pub team: Team,
}
