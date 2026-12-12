use std::num::NonZeroU16;

use campfire_common::DeclaredName;
use campfire_math::Num;
use campfire_values::FilterData;
use serde::{Deserialize, Serialize};

/// A unit type's `combat.mine`, which makes its unit a field of `count` mines: each unit whose
/// body touches it on its layer, of no mine, that may be a target and that one of `touchers`
/// selects, by how the mine's team regards its team and its tags, sets off its `weapon`, an
/// attack of its package, at itself, once until it moves `moved` from where it set it off. Its
/// mines are its life: each detonation spends a share by a damage of the kind `spend`, which
/// never takes it below `least`, and with none its last mine's takes its whole life
/// (demolitions-and-mines.md, A mine is a unit its toucher sets off).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MineData {
    pub weapon: DeclaredName,
    pub touchers: Vec<FilterData>,
    pub count: NonZeroU16,
    pub moved: Num,
    pub spend: DeclaredName,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub least: Option<Num>,
}
