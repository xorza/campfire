use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;
use crate::zero_hour::format::ini::object_ini::module_class::CrateClass;
use crate::zero_hour::format::ini::object_ini::object_kinds::KindMask;

/// An object's crate collide module, as `CrateCollideModuleData` and its class's own read it:
/// the kinds a taker holds every one of, `RequiredKindOf`, and none of, `ForbiddenKindOf`; whether
/// it refuses its own player's units, `ForbidOwnerPlayer`, takes a structure, `BuildingPickup`,
/// takes a human player's units alone, `HumanOnly`, and goes to several takers of one frame,
/// `AllowMultiPickup`; the science its taker's player holds, `PickupScience`, none of none; and
/// what it gives (`CrateCollide::isValidToExecute`).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct IniCrateCollide {
    pub(crate) required: KindMask,
    pub(crate) forbidden: KindMask,
    pub(crate) forbid_owner: bool,
    pub(crate) building_pickup: bool,
    pub(crate) human_only: bool,
    pub(crate) multi_pickup: bool,
    pub(crate) science: Option<String>,
    pub(crate) gift: CrateGift,
}

/// What a crate gives its taker, by its module's class: a `SalvageCrateCollide`'s chances of a
/// weapon's and a level's rise, `WeaponChance` and `LevelChance`, each a share of 1, and the money
/// it pays else, `MinMoney` to `MaxMoney`; a `MoneyCrateCollide`'s money, `MoneyProvided`, and
/// whether it names an `UpgradedBoost`; a `VeterancyCrateCollide`'s range, `EffectRange`, 0 for its
/// taker alone, and whether it adds its owner's levels, `AddsOwnerVeterancy`, or is a pilot's,
/// `IsPilot`; and a `UnitCrateCollide`'s units, `UnitCount` of `UnitName`, none of no name.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum CrateGift {
    Salvage {
        weapon_chance: f32,
        level_chance: f32,
        money: [i32; 2],
    },
    Money {
        provided: i32,
        boosted: bool,
    },
    Veterancy {
        range: i32,
        adds_owner: bool,
        pilot: bool,
    },
    Unit {
        count: i32,
        name: Option<String>,
    },
}

impl IniCrateCollide {
    /// The module a `Behavior` line of the class `class` opens, as the game makes it: every
    /// taker of no kind's test, no science and no flag; a salvage of a weapon's chance of 1, a
    /// level's of 0.25 and money from 25 to 75, as `SalvageCrateCollideModuleData` starts; and every
    /// other class's numbers 0.
    pub(crate) fn new(class: CrateClass) -> Self {
        let gift = match class {
            CrateClass::Salvage => CrateGift::Salvage {
                weapon_chance: 1.0,
                level_chance: 0.25,
                money: [25, 75],
            },
            CrateClass::Money => CrateGift::Money {
                provided: 0,
                boosted: false,
            },
            CrateClass::Veterancy => CrateGift::Veterancy {
                range: 0,
                adds_owner: false,
                pilot: false,
            },
            CrateClass::Unit => CrateGift::Unit {
                count: 0,
                name: None,
            },
        };
        Self {
            required: KindMask::default(),
            forbidden: KindMask::default(),
            forbid_owner: false,
            building_pickup: false,
            human_only: false,
            multi_pickup: false,
            science: None,
            gift,
        }
    }

    /// Reads a line of the module: whether it is one of its fields, its class's own among them.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        match word {
            "requiredkindof" => self.required.set_by(at)?,
            "forbiddenkindof" => self.forbidden.set_by(at)?,
            "forbidownerplayer" => self.forbid_owner = at.yes()?,
            "buildingpickup" => self.building_pickup = at.yes()?,
            "humanonly" => self.human_only = at.yes()?,
            "allowmultipickup" => self.multi_pickup = at.yes()?,
            "pickupscience" => self.science = at.named()?.map(str::to_owned),
            _ => return self.gift.field(word, at),
        }
        Ok(true)
    }
}

impl CrateGift {
    /// Reads a line of its class's own: whether it is one of its fields.
    fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        match (self, word) {
            (Self::Salvage { weapon_chance, .. }, "weaponchance") => {
                *weapon_chance = at.real()? / 100.0;
            }
            (Self::Salvage { level_chance, .. }, "levelchance") => {
                *level_chance = at.real()? / 100.0;
            }
            (Self::Salvage { money, .. }, "minmoney") => money[0] = at.int()?,
            (Self::Salvage { money, .. }, "maxmoney") => money[1] = at.int()?,
            (Self::Money { provided, .. }, "moneyprovided") => *provided = at.int()?,
            (Self::Money { boosted, .. }, "upgradedboost") => *boosted = true,
            (Self::Veterancy { range, .. }, "effectrange") => *range = at.int()?,
            (Self::Veterancy { adds_owner, .. }, "addsownerveterancy") => *adds_owner = at.yes()?,
            (Self::Veterancy { pilot, .. }, "ispilot") => *pilot = at.yes()?,
            (Self::Unit { count, .. }, "unitcount") => *count = at.int()?,
            (Self::Unit { name, .. }, "unitname") => *name = at.named()?.map(str::to_owned),
            _ => return Ok(false),
        }
        Ok(true)
    }
}
