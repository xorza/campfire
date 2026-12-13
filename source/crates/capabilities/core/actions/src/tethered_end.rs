use serde::{Deserialize, Serialize};

/// How an end of the tethered ends each: it dies after the tick's damage, so its death actions
/// run, as Zero Hour's remote charges blow at their Colonel's command, or it leaves with no
/// death, as `GenerateMinefieldBehavior` destroys the mines it laid to lay others.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TetheredEnd {
    Dies,
    Leaves,
}
