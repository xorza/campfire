use campfire_common::{EnumIdents, NamedEnum};
use campfire_script::enum_script_arg;
use campfire_values::{EngineEnum, PerkId, ScriptEnum};
use serde::{Deserialize, Serialize};

/// A perk its player may not learn, and how its panel shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BarredPerk {
    pub perk: PerkId,
    pub shown: PerkBar,
}

/// How its player's panel shows a perk it may not learn: in its place and dimmed, or not at all.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, EnumIdents, NamedEnum,
)]
pub enum PerkBar {
    Dimmed,
    Hidden,
}

/// `PerkBar::Hidden` and the others in scripts.
impl ScriptEnum for PerkBar {
    const ENUM: EngineEnum = EngineEnum::new("PerkBar");
    const SCRIPT_NAMES: &'static [&'static str] = &Self::IDENTS;
}

enum_script_arg!(PerkBar);
