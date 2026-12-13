use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;

/// A `GenerateMinefieldBehavior`, an upgrade module, as its lines write it, its defaults
/// `GenerateMinefieldBehaviorModuleData`'s: the object of each mine it lays, `MineName`; how far
/// from its object's center its rings reach, `DistanceAroundObject`, none for `GameData.ini`'s
/// `StandardMinefieldDistance`; whether it lays them as its object dies rather than at its
/// upgrade, `GenerateOnlyOnDeath`; whether it lays rings a mine's width apart about its object's
/// footprint, `SmartBorder`, each a circle with `AlwaysCircular`, and a mine at its center unless
/// `SmartBorderSkipInterior`; and the share of a mine's radius whose overlap with a structure
/// skips the mine, `SkipIfThisMuchUnderStructure`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct IniMinefieldMaker {
    pub(crate) mine: Option<String>,
    pub(crate) distance: Option<f32>,
    pub(crate) on_death: bool,
    pub(crate) smart_border: bool,
    pub(crate) circular: bool,
    pub(crate) skips_interior: bool,
    pub(crate) under_structure: f32,
}

impl Default for IniMinefieldMaker {
    fn default() -> Self {
        Self {
            mine: None,
            distance: None,
            on_death: false,
            smart_border: false,
            circular: false,
            skips_interior: true,
            under_structure: 0.33,
        }
    }
}

impl IniMinefieldMaker {
    /// Takes the module's line of `word`, a field it reads or another; the share is a percent, as
    /// `parsePercentToReal` reads it.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<(), IniError> {
        match word {
            "minename" => self.mine = at.named()?.map(str::to_owned),
            "distancearoundobject" => self.distance = Some(at.real()?),
            "generateonlyondeath" => self.on_death = at.yes()?,
            "smartborder" => self.smart_border = at.yes()?,
            "alwayscircular" => self.circular = at.yes()?,
            "smartborderskipinterior" => self.skips_interior = at.yes()?,
            "skipifthismuchunderstructure" => self.under_structure = at.real()? / 100.0,
            _ => {}
        }
        Ok(())
    }
}
