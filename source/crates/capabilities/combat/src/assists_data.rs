use core::num::NonZeroU8;

use campfire_common::DeclaredName;
use serde::{Deserialize, Serialize};

/// A unit type's `combat.assists`, how its unit answers a call for help: the shots it fires at the
/// unit called, and the modifier of its package it holds while it does, if one
/// (projectiles-that-can-be-shot.md, An attack may ask for help).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AssistsData {
    pub shots: NonZeroU8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modifier: Option<DeclaredName>,
}
