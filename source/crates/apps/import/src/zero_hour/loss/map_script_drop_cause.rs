use campfire_common::EnumAll;
use serde::{Deserialize, Serialize};

/// Why a map's scripts keep a part of the original's that the mode does not run, by the map's
/// name and the part's (09-zero-hour.md, A map's scripts run as its mode's).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, EnumAll, Serialize, Deserialize)]
pub enum MapScriptDropCause {
    /// A condition or an action of a kind the rules package's mode does not run, kept with no
    /// parameter: a condition that never holds, an action that does nothing.
    NotRun,
    /// A name of an object of the original that the map's import made no unit of, which no
    /// script finds.
    NoUnit,
    /// A template of the original that a script creates a unit of and the package made no unit
    /// type of: the script creates none.
    NoType,
    /// A script of a call of a version that names no kind, which the game reads by its number in
    /// its own list of kinds: the script is dropped, never run.
    Unnamed,
    /// A transport of a team's reinforcement that delivers its payload from the air, as a cargo
    /// plane drops paratroopers: the team's units come at its destination, of no transport and
    /// no flight (09-zero-hour.md, A reinforcement's delivery from the air).
    Delivers,
    /// A caption of a label the install's string table holds no text of, which shows none.
    NoText,
}
