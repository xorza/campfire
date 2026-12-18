use serde::{Deserialize, Serialize};

/// How a match on a map ends: by the mode's victory, or by the map's own scripts alone, as
/// OpenRA's mission map drops its rules' `ConquestVictoryConditions` and the original's
/// `VictoryConditions` judge a multiplayer game alone (campaign.md, A mission ends by its scripts).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MapVictory {
    #[default]
    Mode,
    Scripts,
}
