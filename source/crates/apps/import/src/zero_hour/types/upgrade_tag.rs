use campfire_common::DeclaredName;

use crate::zero_hour::error::NameError;
use crate::zero_hour::format::ini::object_ini::ini_upgrade_module::{
    IniUpgradeModule, UpgradeEffect,
};
use crate::zero_hour::rules::import_name::ImportName;

/// The tag the look of `module`'s object tests for its effect, which the module's modifier gives
/// (09-zero-hour.md, An upgrade's look is a tag): the name of the model condition it sets, as
/// its object's states name it, `power_plant_upgraded` of a `PowerPlantUpgrade`, which sets
/// `POWER_PLANT_UPGRADED`, and its `ConditionFlag` of a `ModelConditionUpgrade`; and of a
/// `SubObjectsUpgrade`, which sets no condition, `<first trigger>_subobjects`, which its object's
/// models name, of a `CommandSetUpgrade`, `<first trigger>_commandset`, which its object's
/// panel of the set names, and of a `CountermeasuresBehavior`, `<first trigger>_decoys`, which
/// its decoys' `when` names. None for a module of another effect, of no flag, of no set or of no
/// trigger; an error past the bytes a name holds.
pub(crate) fn of(module: &IniUpgradeModule) -> Result<Option<DeclaredName>, NameError> {
    let name = match &module.effect {
        UpgradeEffect::PowerPlant => return Ok(Some(extended())),
        UpgradeEffect::ModelCondition { flag: Some(flag) } => ImportName::latin(flag),
        UpgradeEffect::SubObjects { .. } => match module.triggers.first() {
            Some(first) => return ImportName::latin(first).suffixed("subobjects").map(Some),
            None => return Ok(None),
        },
        UpgradeEffect::CommandSet { set: Some(_), .. } => match module.triggers.first() {
            Some(first) => return ImportName::latin(first).suffixed("commandset").map(Some),
            None => return Ok(None),
        },
        UpgradeEffect::Countermeasures(_) => match module.triggers.first() {
            Some(first) => return ImportName::latin(first).suffixed("decoys").map(Some),
            None => return Ok(None),
        },
        _ => return Ok(None),
    };
    name.declared().map(Some)
}

/// The condition `PowerPlantUpdate::extendRods` sets once its rods are out, the tag of a
/// `PowerPlantUpgrade`.
const EXTENDED: &str = "power_plant_upgraded";

/// The condition `PowerPlantUpdate::extendRods` sets while its rods extend, before `EXTENDED`.
const EXTENDING: &str = "power_plant_upgrading";

/// The tag of a plant whose rods are out, `power_plant_upgraded` (upgrades-left.md, The rods
/// extend for a time).
pub(crate) fn extended() -> DeclaredName {
    DeclaredName::new(EXTENDED).expect("a name of words")
}

/// The tag of a plant whose rods extend, `power_plant_upgrading`, which it holds for its
/// `RodsExtendTime` before `extended` (upgrades-left.md, The rods extend for a time).
pub(crate) fn extending() -> DeclaredName {
    DeclaredName::new(EXTENDING).expect("a name of words")
}
