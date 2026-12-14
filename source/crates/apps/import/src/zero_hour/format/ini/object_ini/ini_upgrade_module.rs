use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;
use crate::zero_hour::format::ini::object_ini::ini_auto_heal::IniAutoHeal;
use crate::zero_hour::format::ini::object_ini::ini_countermeasures::IniCountermeasures;
use crate::zero_hour::format::ini::object_ini::ini_minefield_maker::IniMinefieldMaker;
use crate::zero_hour::format::ini::object_ini::ini_spy_vision::IniSpyVision;
use crate::zero_hour::format::ini::object_ini::module_class::UpgradeClass;
use crate::zero_hour::format::ini::object_ini::object_kinds::KindMask;

/// An object's upgrade module, as `UpgradeMuxData` and its module's data read it: what it does, the
/// upgrades any one of which, or with `all` every one, triggers it, `TriggeredBy` and
/// `RequiresAllTriggers`, those that keep it from triggering, `ConflictsWith`, and those it
/// removes from its object as it runs, `RemovesUpgrades`, each list as its last line gives it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct IniUpgradeModule {
    pub(crate) effect: UpgradeEffect,
    pub(crate) triggers: Vec<String>,
    pub(crate) conflicts: Vec<String>,
    pub(crate) removes: Vec<String>,
    pub(crate) all: bool,
}

/// What an upgrade module does.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum UpgradeEffect {
    /// `ArmorUpgrade`: its object takes its armor set of `PLAYER_UPGRADE`.
    Armor,
    /// `WeaponSetUpgrade`: its object takes its weapon set of `PLAYER_UPGRADE`.
    WeaponSet,
    /// `WeaponBonusUpgrade`: its object's weapons take their bonuses of `PLAYER_UPGRADE`.
    WeaponBonus,
    /// `MaxHealthUpgrade`: its object's most life rises by `add`, its life changing by `change`.
    MaxHealth { add: f32, change: HealthChange },
    /// `PowerPlantUpgrade`: its player's power rises and its object's rods extend, as its
    /// `PowerPlantUpdate` sets `POWER_PLANT_UPGRADED`.
    PowerPlant,
    /// `RadarUpgrade`: its object gives its player a radar (`Player::hasRadar`), which its
    /// player's shortage of power turns off unless it is `DisableProof` (`Player::disableRadar`).
    Radar { disable_proof: bool },
    /// `ModelConditionUpgrade`: its object holds the model condition `flag`, its
    /// `ConditionFlag`, none for none named.
    ModelCondition { flag: Option<String> },
    /// `SubObjectsUpgrade`: its object's drawable shows the sub-objects `show` and hides `hide`,
    /// its `ShowSubObjects` and `HideSubObjects`, in every state.
    SubObjects {
        show: Vec<String>,
        hide: Vec<String>,
    },
    /// `ObjectCreationUpgrade`: its object runs the creation list `list`, its `UpgradeObject`,
    /// none for none named.
    ObjectCreation { list: Option<String> },
    /// `PassengersFireUpgrade`: its object's passengers fire from it.
    PassengersFire,
    /// `StealthUpgrade`: its object may stealth, as it sets `OBJECT_STATUS_CAN_STEALTH`.
    Stealth,
    /// `AutoHealBehavior`: its object heals itself or the units round it.
    AutoHeal(IniAutoHeal),
    /// `CountermeasuresBehavior`: its object throws decoys at the missiles fired at it.
    Countermeasures(IniCountermeasures),
    /// `GenerateMinefieldBehavior`: its object lays mines about itself.
    Minefield(IniMinefieldMaker),
    /// `CommandSetUpgrade`: its object takes the command set `set`, its `CommandSet`, none for
    /// none named, or the set `alt`, its `CommandSetAlt`, once its player or it holds its
    /// `TriggerAlt`, none for none named.
    CommandSet {
        set: Option<String>,
        alt: Option<String>,
    },
    /// `LocomotorSetUpgrade`: its object moves by its `SET_NORMAL_UPGRADED` locomotors in place
    /// of its `SET_NORMAL`, as it sets its AI's `setLocomotorUpgrade(true)`.
    LocomotorSet,
    /// `ExperienceScalarUpgrade`: its object's experience scalar rises by `add`, its
    /// `AddXPScalar`.
    ExperienceScalar { add: f32 },
    /// `GrantScienceUpgrade`: its object's player gains the science `science`, its
    /// `GrantScience`, none for none named.
    GrantScience { science: Option<String> },
    /// `UnpauseSpecialPowerUpgrade`: its object's power `power`, its `SpecialPowerTemplate`, none
    /// for none named, starts its countdown again if it was paused.
    UnpausePower { power: Option<String> },
    /// `CostModifierUpgrade`: its object's player pays for what it makes of every kind of
    /// `kinds`, its `EffectKindOf`, `share` more, its `Percentage` as a fraction of 1.
    CostModifier { kinds: KindMask, share: f32 },
    /// `SpyVisionUpdate`: its object's team sees what the enemy units of its kinds see.
    SpyVision(IniSpyVision),
    /// `ReplaceObjectUpgrade`: its object goes and an object of the template `object`, its
    /// `ReplaceObject`, none for none named, stands in its place.
    ReplaceObject { object: Option<String> },
    /// Any other upgrade module, by its class's name as the object writes it.
    Other(String),
}

/// How a `MaxHealthUpgrade` changes its object's life, of `TheMaxHealthChangeTypeNames`,
/// `SAME_CURRENTHEALTH` by default.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HealthChange {
    SameCurrent,
    PreserveRatio,
    AddCurrentToo,
    FullyHeal,
}

impl HealthChange {
    /// Each change by its name.
    pub(crate) const NAMED: [(&'static str, Self); 4] = [
        ("SAME_CURRENTHEALTH", Self::SameCurrent),
        ("PRESERVE_RATIO", Self::PreserveRatio),
        ("ADD_CURRENT_HEALTH_TOO", Self::AddCurrentToo),
        ("FULLY_HEAL", Self::FullyHeal),
    ];
}

impl IniUpgradeModule {
    /// The module a `Behavior` line of the class `class` opens, as the game makes it, of no
    /// trigger; one of a class whose effect the import does not read keeps `token`, its class as
    /// the line names it.
    pub(crate) fn new(class: UpgradeClass, token: &str) -> Self {
        let effect = match class {
            UpgradeClass::Armor => UpgradeEffect::Armor,
            UpgradeClass::WeaponSet => UpgradeEffect::WeaponSet,
            UpgradeClass::WeaponBonus => UpgradeEffect::WeaponBonus,
            UpgradeClass::MaxHealth => UpgradeEffect::MaxHealth {
                add: 0.0,
                change: HealthChange::SameCurrent,
            },
            UpgradeClass::PowerPlant => UpgradeEffect::PowerPlant,
            UpgradeClass::Radar => UpgradeEffect::Radar {
                disable_proof: false,
            },
            UpgradeClass::ModelCondition => UpgradeEffect::ModelCondition { flag: None },
            UpgradeClass::SubObjects => UpgradeEffect::SubObjects {
                show: Vec::new(),
                hide: Vec::new(),
            },
            UpgradeClass::ObjectCreation => UpgradeEffect::ObjectCreation { list: None },
            UpgradeClass::PassengersFire => UpgradeEffect::PassengersFire,
            UpgradeClass::Stealth => UpgradeEffect::Stealth,
            UpgradeClass::AutoHeal => UpgradeEffect::AutoHeal(IniAutoHeal::default()),
            UpgradeClass::Countermeasures => {
                UpgradeEffect::Countermeasures(IniCountermeasures::default())
            }
            UpgradeClass::Minefield => UpgradeEffect::Minefield(IniMinefieldMaker::default()),
            UpgradeClass::CommandSet => UpgradeEffect::CommandSet {
                set: None,
                alt: None,
            },
            UpgradeClass::LocomotorSet => UpgradeEffect::LocomotorSet,
            UpgradeClass::ExperienceScalar => UpgradeEffect::ExperienceScalar { add: 0.0 },
            UpgradeClass::GrantScience => UpgradeEffect::GrantScience { science: None },
            UpgradeClass::UnpausePower => UpgradeEffect::UnpausePower { power: None },
            UpgradeClass::CostModifier => UpgradeEffect::CostModifier {
                kinds: KindMask::NONE,
                share: 0.0,
            },
            UpgradeClass::ReplaceObject => UpgradeEffect::ReplaceObject { object: None },
            UpgradeClass::SpyVision => UpgradeEffect::SpyVision(IniSpyVision::default()),
            UpgradeClass::Other => UpgradeEffect::Other(token.to_owned()),
        };
        Self {
            effect,
            triggers: Vec::new(),
            conflicts: Vec::new(),
            removes: Vec::new(),
            all: false,
        }
    }

    /// The name of its module's class, as the game names it.
    pub(crate) fn class(&self) -> &str {
        match &self.effect {
            UpgradeEffect::Armor => "ArmorUpgrade",
            UpgradeEffect::WeaponSet => "WeaponSetUpgrade",
            UpgradeEffect::WeaponBonus => "WeaponBonusUpgrade",
            UpgradeEffect::MaxHealth { .. } => "MaxHealthUpgrade",
            UpgradeEffect::PowerPlant => "PowerPlantUpgrade",
            UpgradeEffect::Radar { .. } => "RadarUpgrade",
            UpgradeEffect::ModelCondition { .. } => "ModelConditionUpgrade",
            UpgradeEffect::SubObjects { .. } => "SubObjectsUpgrade",
            UpgradeEffect::ObjectCreation { .. } => "ObjectCreationUpgrade",
            UpgradeEffect::PassengersFire => "PassengersFireUpgrade",
            UpgradeEffect::Stealth => "StealthUpgrade",
            UpgradeEffect::AutoHeal(_) => "AutoHealBehavior",
            UpgradeEffect::Countermeasures(_) => "CountermeasuresBehavior",
            UpgradeEffect::Minefield(_) => "GenerateMinefieldBehavior",
            UpgradeEffect::CommandSet { .. } => "CommandSetUpgrade",
            UpgradeEffect::LocomotorSet => "LocomotorSetUpgrade",
            UpgradeEffect::ExperienceScalar { .. } => "ExperienceScalarUpgrade",
            UpgradeEffect::GrantScience { .. } => "GrantScienceUpgrade",
            UpgradeEffect::UnpausePower { .. } => "UnpauseSpecialPowerUpgrade",
            UpgradeEffect::CostModifier { .. } => "CostModifierUpgrade",
            UpgradeEffect::ReplaceObject { .. } => "ReplaceObjectUpgrade",
            UpgradeEffect::SpyVision(_) => "SpyVisionUpdate",
            UpgradeEffect::Other(class) => class,
        }
    }

    /// Takes the module's line of `word`, sub-objects appended as `parseAsciiStringVectorAppend`
    /// appends them; a change type of no name the game lists fails the read, as
    /// `INI::parseIndexList` does.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<(), IniError> {
        let names =
            || -> Vec<String> { at.tokens[1..].iter().map(|&name| name.to_owned()).collect() };
        match (word, &mut self.effect) {
            ("triggeredby", _) => self.triggers = names(),
            ("conflictswith", _) => self.conflicts = names(),
            ("removesupgrades", _) => self.removes = names(),
            ("requiresalltriggers", _) => self.all = at.yes()?,
            ("addmaxhealth", UpgradeEffect::MaxHealth { add, .. }) => *add = at.real()?,
            ("disableproof", UpgradeEffect::Radar { disable_proof }) => {
                *disable_proof = at.yes()?;
            }
            ("conditionflag", UpgradeEffect::ModelCondition { flag }) => {
                *flag = Some(at.value()?.to_ascii_lowercase());
            }
            ("showsubobjects", UpgradeEffect::SubObjects { show, .. }) => show.extend(names()),
            ("hidesubobjects", UpgradeEffect::SubObjects { hide, .. }) => hide.extend(names()),
            ("upgradeobject", UpgradeEffect::ObjectCreation { list }) => {
                *list = Some(at.value()?.to_owned());
            }
            ("commandset", UpgradeEffect::CommandSet { set, .. }) => {
                *set = Some(at.value()?.to_owned());
            }
            ("commandsetalt", UpgradeEffect::CommandSet { alt, .. }) => {
                *alt = Some(at.value()?.to_owned());
            }
            ("addxpscalar", UpgradeEffect::ExperienceScalar { add }) => *add = at.real()?,
            ("grantscience", UpgradeEffect::GrantScience { science }) => {
                *science = Some(at.value()?.to_owned());
            }
            ("specialpowertemplate", UpgradeEffect::UnpausePower { power }) => {
                *power = Some(at.value()?.to_owned());
            }
            ("effectkindof", UpgradeEffect::CostModifier { kinds, .. }) => kinds.set_by(at)?,
            ("percentage", UpgradeEffect::CostModifier { share, .. }) => *share = at.percent()?,
            ("replaceobject", UpgradeEffect::ReplaceObject { object }) => {
                *object = Some(at.value()?.to_owned());
            }
            ("changetype", UpgradeEffect::MaxHealth { change, .. }) => {
                *change = at.listed(&HealthChange::NAMED)?;
            }
            (word, UpgradeEffect::AutoHeal(heal)) => heal.field(word, at)?,
            (word, UpgradeEffect::Countermeasures(decoys)) => decoys.field(word, at)?,
            (word, UpgradeEffect::Minefield(field)) => field.field(word, at)?,
            (word, UpgradeEffect::SpyVision(spy)) => spy.field(word, at)?,
            _ => {}
        }
        Ok(())
    }
}
