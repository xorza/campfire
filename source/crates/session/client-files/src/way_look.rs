use campfire_common::DeclaredName;
use serde::{Deserialize, Serialize};

use crate::death_fall::DeathFall;
use crate::death_motion::DeathMotion;
use crate::death_wrecks::DeathWrecks;

/// What a way of a type's death plays, each effect by its name in the effects file: as its unit
/// dies, at a draw between 35 % and 65 % of the time its death keeps it, and as it goes, of each
/// phase one list drawn at random, as Zero Hour's slow death plays an FX list in its `INITIAL`,
/// `MIDPOINT` and `FINAL` phases (02-engine-core.md, A death plays its phases); the wrecks each
/// phase throws; an aircraft's fall (02-engine-core.md, A death names its wrecks by phase;
/// 02-engine-core.md, An aircraft's death falls as a wreck); and how its drawing moves while its
/// death keeps it (02-engine-core.md, A dying look may sink, collapse or fall).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WayLook {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub start: Vec<DeclaredName>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub middle: Vec<DeclaredName>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub end: Vec<DeclaredName>,
    #[serde(default, skip_serializing_if = "DeathWrecks::is_empty")]
    pub wrecks: DeathWrecks,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fall: Option<DeathFall>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub motion: Option<DeathMotion>,
}

impl WayLook {
    /// The way of no effect.
    pub const NONE: Self = Self {
        start: Vec::new(),
        middle: Vec::new(),
        end: Vec::new(),
        wrecks: DeathWrecks::NONE,
        fall: None,
        motion: None,
    };
}
