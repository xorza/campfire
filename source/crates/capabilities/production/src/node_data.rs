use std::num::NonZeroU32;

use campfire_common::DeclaredName;
use campfire_declarations::{Section, SectionTable};
use campfire_script::{ApiVersion, Status};
use campfire_script::{DataSection, DataTable};
use campfire_values::{FilterData, Share};
use serde::{Deserialize, Serialize};

use crate::frame_point::FramePoint;

/// A unit type's `node` section: a node of the mode's player resource `resource`, holding `amount`
/// as it spawns, what becomes of it once it runs out, `goes` when absent, the point of its frame a
/// worker docks at to gather, none to dock at its body (04-capabilities/production.md, A dock has
/// its point), the points of its frame its waiting workers stand at, in order, none to wait at it
/// (04-capabilities/production.md, A node's workers wait at its places), and its crippling, none
/// when absent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NodeData {
    pub resource: DeclaredName,
    pub amount: NonZeroU32,
    #[serde(default)]
    pub empty: EmptyNode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dock: Option<FramePoint>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub waiting: Vec<FramePoint>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cripple: Option<CrippleData>,
}

/// A node's crippling (04-capabilities/production.md, A node may be crippled): while its life is at
/// most `below` of its most, no worker takes from it, and as it crosses that share it kills each
/// worker in its take there that `kills` selects, by how the node's team regards the worker's and
/// the worker's tags.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CrippleData {
    pub below: Share,
    pub kills: FilterData,
}

/// What becomes of a node that ran out (04-capabilities/production.md, An empty node may stay).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EmptyNode {
    /// It despawns as the tick it ran out in ends.
    #[default]
    Goes,
    /// It stands, and no worker gathers it.
    Stays,
}

impl DataSection for NodeData {
    const TABLE: DataTable = DataTable::new("A unit type's `node`");
}

impl Section for NodeData {
    const TABLE: SectionTable = SectionTable::UnitType;
    const KEY: &'static str = "node";
    const STATUS: Status = Status::Runs(ApiVersion::FIRST);
}
