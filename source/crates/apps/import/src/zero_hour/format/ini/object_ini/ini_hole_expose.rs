use crate::zero_hour::format::ini::death_type::DeathTypes;
use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;

/// An object's `RebuildHoleExposeDie`, as its lines write it: the object of the hole it leaves as
/// it dies, `HoleName`, none for none named; the hole's most life, `HoleMaxHealth`; whether the
/// attacks on it turn to the hole, `TransferAttackers`; the deaths it leaves a hole on,
/// `DeathTypes`; and whether a `VeterancyLevels`, a `RequiredStatus` or an `ExemptStatus` narrows
/// them (`RebuildHoleExposeDie::onDie`, `DieMuxData`).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct IniHoleExpose {
    pub(crate) hole: Option<String>,
    pub(crate) life: f32,
    pub(crate) transfers: bool,
    pub(crate) deaths: DeathTypes,
    pub(crate) narrowed: bool,
}

impl Default for IniHoleExpose {
    /// The module as a `Behavior` line opens it: of no hole, of no life, transferring the attacks,
    /// as `RebuildHoleExposeDieModuleData` starts, on every death.
    fn default() -> Self {
        Self {
            hole: None,
            life: 0.0,
            transfers: true,
            deaths: DeathTypes::ALL,
            narrowed: false,
        }
    }
}

impl IniHoleExpose {
    /// The name of the object the import makes of the hole `building` leaves: its `HoleName`'s,
    /// of the building's body and its own most life, which rebuilds the building
    /// (09-zero-hour.md, A hole is its building's death).
    pub(crate) fn hole_of(building: &str) -> String {
        format!("{building}_Hole")
    }

    /// Reads a line of the module: whether it is one of its fields. A death type of no name the
    /// game lists fails the read.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        let named = || {
            at.tokens[1..]
                .iter()
                .any(|status| !status.eq_ignore_ascii_case("none"))
        };
        match word {
            "holename" => self.hole = at.named()?.map(str::to_owned),
            "holemaxhealth" => self.life = at.real()?,
            "transferattackers" => self.transfers = at.yes()?,
            "deathtypes" => self.deaths = DeathTypes::read(at)?,
            "veterancylevels" | "requiredstatus" | "exemptstatus" => self.narrowed |= named(),
            _ => return Ok(false),
        }
        Ok(true)
    }
}
