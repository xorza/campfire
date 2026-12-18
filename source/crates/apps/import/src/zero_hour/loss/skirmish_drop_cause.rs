use campfire_common::EnumAll;
use serde::{Deserialize, Serialize};

/// Why the skirmish AI's data keeps a name of the original's that it does not convert, by the
/// name (09-zero-hour.md, A script keeps its parts and its parameters by type).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, EnumAll, Serialize, Deserialize)]
pub enum SkirmishDropCause {
    /// An object of the install that a build list, a team or a script names, of no unit type of
    /// the import; a build list's entry and a team's unit of none are dropped.
    NoType,
    /// An object no file of the install defines, which a build list or a team names, dropped.
    NoObject,
    /// A science a script names of no perk of the import.
    NoPerk,
    /// An upgrade a script names of no research of the import.
    NoResearch,
    /// A special power a script names of no action of the import.
    NoPower,
    /// A command button a script names of which no unit type's command set made an action.
    NoButton,
    /// A condition or an action of a kind the rules package's bot does not run, kept.
    NotRun,
    /// A test that a special power completed, of a power an object's completion die completes as
    /// it dies, which the bot does not see, kept.
    Completes,
}
