use serde::{Deserialize, Serialize};

use crate::frame_point::FramePoint;

/// Where a worker docks at a node or a drop-off: the point of its frame it gathers or delivers at
/// (04-capabilities/production.md, A dock has its point), and the drive it enters and leaves by,
/// none to come and go as it will (04-capabilities/production.md, A dock may drive its gatherer
/// through).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GatherDock {
    pub at: FramePoint,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drive: Option<DockDrive>,
}

/// A dock's drive: the points of its frame its worker enters at, `start`, and leaves by, `end`,
/// as `DockUpdate` reads `DockStart` and `DockEnd`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DockDrive {
    pub start: FramePoint,
    pub end: FramePoint,
}
