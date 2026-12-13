use crate::zero_hour::format::ini::death_type::DeathTypes;
use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;

/// An object's `EjectPilotDie`, as its lines write it: the list it creates as its object dies on
/// the ground, `GroundCreationList`, and in the air, `AirCreationList`, none for none named; the
/// deaths it ejects on, `DeathTypes`; the levels it ejects at, `VeterancyLevels`, a flag each of
/// `VETERANCY_LEVELS`; whether its `ExemptStatus` names `HIJACKED`; and whether a `RequiredStatus`
/// or its `ExemptStatus` names another status (`EjectPilotDie::onDie`, `DieMuxData`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct IniEjectPilot {
    pub(crate) ground: Option<String>,
    pub(crate) air: Option<String>,
    pub(crate) deaths: DeathTypes,
    pub(crate) levels: u32,
    pub(crate) spares_hijacked: bool,
    pub(crate) status: bool,
}

impl Default for IniEjectPilot {
    /// The module as a `Behavior` line opens it: of no list, of every death, level and status.
    fn default() -> Self {
        Self {
            ground: None,
            air: None,
            deaths: DeathTypes::ALL,
            levels: (1 << Self::VETERANCY_LEVELS.len()) - 1,
            spares_hijacked: false,
            status: false,
        }
    }
}

impl IniEjectPilot {
    /// The levels a `VeterancyLevels` line names, `TheVeterancyNames`, a flag each in their order.
    pub(crate) const VETERANCY_LEVELS: [&str; 4] = ["regular", "veteran", "elite", "heroic"];

    /// Reads a line of the module: whether it is one of its fields. A death type or a level of no
    /// name the game lists fails the read.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        let named = || {
            at.tokens[1..]
                .iter()
                .filter(|status| !status.eq_ignore_ascii_case("none"))
        };
        match word {
            "groundcreationlist" => self.ground = at.named()?.map(str::to_owned),
            "aircreationlist" => self.air = at.named()?.map(str::to_owned),
            "deathtypes" => self.deaths = DeathTypes::read(at)?,
            "veterancylevels" => self.levels = at.flags_from_all(&Self::VETERANCY_LEVELS)?,
            "exemptstatus" => {
                for status in named() {
                    if status.eq_ignore_ascii_case("hijacked") {
                        self.spares_hijacked = true;
                    } else {
                        self.status = true;
                    }
                }
            }
            "requiredstatus" => self.status |= named().next().is_some(),
            _ => return Ok(false),
        }
        Ok(true)
    }
}
