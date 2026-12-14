use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;

/// An object's `SpectreGunshipDeploymentUpdate`, as its lines write it, each as
/// `SpectreGunshipDeploymentUpdateModuleData` starts it: its power, `SpecialPowerTemplate`; the
/// object it makes, `GunshipTemplateName`, none; the science its player must hold beside the
/// power's for it to act, `RequiredScience`, none, as the first of an object's modules of one
/// power that passes acts (`SpecialPowerModule::initiateIntentToDoSpecialPower`); and the point of
/// the map's edge it makes its object at, `CreateLocation`, the farthest from the aim
/// (other-powers.md, The Spectre Gunship is a run that orbits).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct IniGunshipDeployment {
    pub(crate) power: Option<String>,
    pub(crate) gunship: Option<String>,
    pub(crate) science: Option<String>,
    pub(crate) location: GunshipLocation,
}

/// Where a gunship's deployment makes its gunship, `TheGunshipCreateLocTypeNames`: the point of
/// the map's edge nearest its building, farthest from it, nearest the aim, or farthest from it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum GunshipLocation {
    NearSource,
    FarFromSource,
    NearTarget,
    #[default]
    FarFromTarget,
}

impl IniGunshipDeployment {
    /// Reads a line of the module: whether it is one of its fields.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        let named = || Ok::<_, IniError>(at.named()?.map(str::to_owned));
        match word {
            "specialpowertemplate" => self.power = named()?,
            "gunshiptemplatename" => self.gunship = named()?,
            "requiredscience" => self.science = named()?,
            "createlocation" => {
                self.location = at.listed(&[
                    ("create_at_edge_near_source", GunshipLocation::NearSource),
                    (
                        "create_at_edge_farthest_from_source",
                        GunshipLocation::FarFromSource,
                    ),
                    ("create_at_edge_near_target", GunshipLocation::NearTarget),
                    (
                        "create_at_edge_farthest_from_target",
                        GunshipLocation::FarFromTarget,
                    ),
                ])?;
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}
