use campfire_common::EnumAll;
use serde::{Deserialize, Serialize};

/// Why the import drops an object's `CountermeasuresBehavior` (projectiles-that-can-be-shot.md, A
/// type may throw decoys).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, EnumAll, Serialize, Deserialize)]
pub enum DecoyDropCause {
    /// It names no `FlareTemplateName`, or one no file defines, or whose type the import cannot
    /// name.
    NoFlare,
    /// Its flare has no `LifetimeUpdate`, or one of a range of lifetimes, where a decoy lives one
    /// time.
    FlareLife,
    /// It names no trigger, or a trigger no file defines, or a first one whose tag passes the
    /// bytes a name holds.
    Trigger,
    /// Its volley's size or its count of volleys is not from 1 to 255, its chance not from 0 to
    /// 1, or a time no number of milliseconds the engine holds, its flare's life or the time
    /// between its volleys none.
    BadNumber,
}
