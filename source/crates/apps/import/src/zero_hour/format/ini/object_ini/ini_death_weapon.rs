use crate::zero_hour::format::ini::death_type::DeathTypes;
use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;
use crate::zero_hour::format::ini::object_ini::ini_status_test::IniStatusTest;

/// An object's `FireWeaponWhenDeadBehavior`, as its lines write it: the weapon it fires at its
/// object's place as the object dies, `DeathWeapon`, none for none named; the deaths it fires on,
/// `DeathTypes`; whether its `VeterancyLevels` hold `REGULAR`; its `RequiredStatus` and
/// `ExemptStatus`; whether it is active from its object's creation,
/// `StartsActive`; and the upgrades any one of which, or with `all` every one, makes it active,
/// `TriggeredBy` and `RequiresAllTriggers`, and those whose holder it never fires for,
/// `ConflictsWith` (`FireWeaponWhenDeadBehavior::onDie`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct IniDeathWeapon {
    pub(crate) weapon: Option<String>,
    pub(crate) deaths: DeathTypes,
    pub(crate) regular: bool,
    pub(crate) status: IniStatusTest,
    pub(crate) starts_active: bool,
    pub(crate) triggers: Vec<String>,
    pub(crate) conflicts: Vec<String>,
    pub(crate) all: bool,
}

impl Default for IniDeathWeapon {
    /// The module as a `Behavior` line opens it: no weapon, of every death, level and status,
    /// inactive, of no trigger.
    fn default() -> Self {
        Self {
            weapon: None,
            deaths: DeathTypes::ALL,
            regular: true,
            status: IniStatusTest::default(),
            starts_active: false,
            triggers: Vec::new(),
            conflicts: Vec::new(),
            all: false,
        }
    }
}

impl IniDeathWeapon {
    /// The levels a `VeterancyLevels` line names, `TheVeterancyNames`.
    const VETERANCY_LEVELS: [&str; 4] = ["regular", "veteran", "elite", "heroic"];

    /// Reads a line of the module: whether it is one of its fields. A death type or a level of no
    /// name the game lists fails the read.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        let names = || at.tokens[1..].iter().map(|&name| name.to_owned()).collect();
        match word {
            "deathweapon" => self.weapon = at.named()?.map(str::to_owned),
            "deathtypes" => self.deaths = DeathTypes::read(at)?,
            "veterancylevels" => {
                self.regular = at.flags_from_all(&Self::VETERANCY_LEVELS)? & 1 != 0;
            }
            "startsactive" => self.starts_active = at.yes()?,
            "triggeredby" => self.triggers = names(),
            "conflictswith" => self.conflicts = names(),
            "requiresalltriggers" => self.all = at.yes()?,
            _ => return Ok(self.status.field(word, at)),
        }
        Ok(true)
    }
}
