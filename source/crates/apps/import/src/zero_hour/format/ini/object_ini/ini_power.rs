use crate::zero_hour::format::ini::creation_list_ini::{
    CreationListIni, CreationNugget, IniAttack,
};
use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;

/// An object's special powers, as their modules read them: each `OCLSpecialPower`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct IniPowers {
    pub(crate) ocl: Vec<IniOclPower>,
}

/// An `OCLSpecialPower`: its power's template, `SpecialPowerTemplate`, the creation list it makes,
/// `OCL`, the list each science upgrades it to, `UpgradeOCL`, in their order, where it makes the
/// list, `CreateLocation`, and whether its countdown starts paused, `StartsPaused`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct IniOclPower {
    pub(crate) power: Option<String>,
    pub(crate) list: Option<String>,
    pub(crate) upgrades: Vec<UpgradeList>,
    pub(crate) location: CreateLocation,
    pub(crate) paused: bool,
}

/// Where an `OCLSpecialPower` makes its list, `TheOCLCreateLocTypeNames`: at the play area's edge
/// nearest its building, or nearest the aim, or farthest from it, where its player aims, above the
/// aim, or on its building, `CREATE_AT_EDGE_NEAR_SOURCE` by default, as
/// `OCLSpecialPowerModuleData` starts it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum CreateLocation {
    #[default]
    EdgeNearSource,
    EdgeNearTarget,
    EdgeFarthestFromTarget,
    AtLocation,
    AboveLocation,
    OwnerObject,
}

/// An `UpgradeOCL` line: the science and the creation list it makes in place of the power's own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct UpgradeList {
    pub(crate) science: String,
    pub(crate) list: String,
}

impl IniOclPower {
    /// The attack its list orders its building, of `lists`: of a list of one `Attack` nugget and
    /// no upgrade of it (superweapons.md, The Scud Storm is an attack its power orders).
    pub(crate) fn attack<'r>(&self, lists: &'r CreationListIni) -> Option<&'r IniAttack> {
        let nuggets = lists.lists().get(self.list.as_deref()?)?;
        match nuggets.as_slice() {
            [CreationNugget::Attack(attack)] if self.upgrades.is_empty() => Some(attack),
            _ => None,
        }
    }

    /// The weapon its list fires at its point, of `lists`: of a list of one `FireWeapon` nugget
    /// that names one, and no upgrade of it (superweapons.md, The Nuclear Missile is a cast of its
    /// missile).
    pub(crate) fn fired<'r>(&self, lists: &'r CreationListIni) -> Option<&'r str> {
        let nuggets = lists.lists().get(self.list.as_deref()?)?;
        match nuggets.as_slice() {
            [CreationNugget::FireWeapon(weapon)] if self.upgrades.is_empty() => weapon.as_deref(),
            _ => None,
        }
    }
}

impl IniPowers {
    /// Starts an `OCLSpecialPower`, as the game starts it.
    pub(crate) fn open(&mut self) {
        self.ocl.push(IniOclPower::default());
    }

    /// Takes the line of `word` of the open power, a field it reads or another.
    pub(crate) fn module_field(&mut self, word: &str, at: &IniLine<'_>) -> Result<(), IniError> {
        let power = self.ocl.last_mut().expect("a power's module is open");
        match word {
            "specialpowertemplate" => power.power = Some(at.value()?.to_owned()),
            "ocl" => power.list = Some(at.value()?.to_owned()),
            "upgradeocl" => {
                let list = at
                    .tokens
                    .get(2)
                    .ok_or(IniError::NoValue { line: at.number })?;
                power.upgrades.push(UpgradeList {
                    science: at.value()?.to_owned(),
                    list: (*list).to_owned(),
                });
            }
            "createlocation" => {
                let value = at.value()?.to_ascii_lowercase();
                power.location = match value.as_str() {
                    "create_at_edge_near_source" => CreateLocation::EdgeNearSource,
                    "create_at_edge_near_target" => CreateLocation::EdgeNearTarget,
                    "create_at_location" => CreateLocation::AtLocation,
                    "create_at_edge_farthest_from_target" => CreateLocation::EdgeFarthestFromTarget,
                    "create_above_location" => CreateLocation::AboveLocation,
                    "use_owner_object" => CreateLocation::OwnerObject,
                    _ => return Err(IniError::NotListed { line: at.number }),
                };
            }
            "startspaused" => power.paused = at.yes()?,
            _ => {}
        }
        Ok(())
    }
}
