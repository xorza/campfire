use crate::zero_hour::format::ini::death_type::DeathTypes;
use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;

/// An object's `FireWeaponWhenDeadBehavior`, as its lines write it: the weapon it fires at its
/// object's place as the object dies, `DeathWeapon`, none for none named; the deaths it fires on,
/// `DeathTypes`; whether its `VeterancyLevels` hold `REGULAR`; whether a `RequiredStatus` or an
/// `ExemptStatus` names a status; whether it is active from its object's creation,
/// `StartsActive`; and the upgrades any one of which, or with `all` every one, makes it active,
/// `TriggeredBy` and `RequiresAllTriggers`, and those whose holder it never fires for,
/// `ConflictsWith` (`FireWeaponWhenDeadBehavior::onDie`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct IniDeathWeapon {
    pub(crate) weapon: Option<String>,
    pub(crate) deaths: DeathTypes,
    pub(crate) regular: bool,
    pub(crate) status: bool,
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
            status: false,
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
            "requiredstatus" | "exemptstatus" => {
                let mut named = at.tokens[1..].iter();
                self.status |= named.any(|status| !status.eq_ignore_ascii_case("none"));
            }
            "startsactive" => self.starts_active = at.yes()?,
            "triggeredby" => self.triggers = names(),
            "conflictswith" => self.conflicts = names(),
            "requiresalltriggers" => self.all = at.yes()?,
            _ => return Ok(false),
        }
        Ok(true)
    }
}
