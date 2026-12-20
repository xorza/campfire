use serde::{Deserialize, Serialize};

/// A stance as the mode declares it, in `[stances.<name>]`: whether a unit of it takes a target
/// by its idle scan, whether it takes one at all, and how it walks where it is ordered to move
/// (04-capabilities/control.md, A unit may hold a stance). A unit of no stance scans, attacks and
/// moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StanceData {
    #[serde(default = "StanceData::yes")]
    pub scan: bool,
    #[serde(default = "StanceData::yes")]
    pub attacks: bool,
    #[serde(default)]
    pub moves: StanceMoves,
}

/// How a unit of a stance walks where an order moves it: as a move, or as an attack-move.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StanceMoves {
    #[default]
    Move,
    Attack,
}

impl StanceData {
    /// How a unit of no stance holds back: not at all.
    pub const NONE: Self = Self {
        scan: true,
        attacks: true,
        moves: StanceMoves::Move,
    };

    const fn yes() -> bool {
        true
    }
}
