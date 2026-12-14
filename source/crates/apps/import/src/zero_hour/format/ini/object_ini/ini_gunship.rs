use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;

/// An object's `SpectreGunshipUpdate`, as its lines write it, each as
/// `SpectreGunshipUpdateModuleData` starts it: its power, `SpecialPowerTemplate`; the portable
/// structure it makes inside it as it is made, `GattlingTemplateName`, and the weapon it fires
/// beside, `HowitzerWeaponTemplate`, each none; its circle's radius, `GunshipOrbitRadius`, 250,
/// the share of the way out it leads its circle by, `OrbitInsertionSlope`, 0.7, and the
/// milliseconds it circles for, `OrbitTime`, 0; its attack area's radius, `AttackAreaRadius`, 200,
/// and its reticle's, `TargetingReticleRadius`, 25; the milliseconds between two looks,
/// `HowitzerFiringRate`, none of no line, which starts it at 10 frames; how far its gattling's
/// shot walks a frame, `StrafingIncrement`, 20; the milliseconds the shot stands before its
/// howitzer follows, `HowitzerFollowLag`, 0; and the most its howitzer's shot strays on each axis,
/// `RandomOffsetForHowitzer`, 20 (other-powers.md, The Spectre Gunship is a run that orbits).
/// Its times are whole milliseconds, as `parseDurationUnsignedInt` reads them.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct IniGunship {
    pub(crate) power: Option<String>,
    pub(crate) gattling: Option<String>,
    pub(crate) howitzer: Option<String>,
    pub(crate) radius: f32,
    pub(crate) slope: f32,
    pub(crate) orbit_ms: u32,
    pub(crate) area: f32,
    pub(crate) reticle: f32,
    pub(crate) every_ms: Option<u32>,
    pub(crate) step: f32,
    pub(crate) lag_ms: u32,
    pub(crate) spread: f32,
}

impl Default for IniGunship {
    fn default() -> Self {
        Self {
            power: None,
            gattling: None,
            howitzer: None,
            radius: 250.0,
            slope: 0.7,
            orbit_ms: 0,
            area: 200.0,
            reticle: 25.0,
            every_ms: None,
            step: 20.0,
            lag_ms: 0,
            spread: 20.0,
        }
    }
}

impl IniGunship {
    /// Reads a line of the module: whether it is one of its fields.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        let named = || Ok::<_, IniError>(at.named()?.map(str::to_owned));
        let ms = || u32::try_from(at.int()?).map_err(|_| IniError::Range { line: at.number });
        match word {
            "specialpowertemplate" => self.power = named()?,
            "gattlingtemplatename" => self.gattling = named()?,
            "howitzerweapontemplate" => self.howitzer = named()?,
            "gunshiporbitradius" => self.radius = at.real()?,
            "orbitinsertionslope" => self.slope = at.real()?,
            "orbittime" => self.orbit_ms = ms()?,
            "attackarearadius" => self.area = at.real()?,
            "targetingreticleradius" => self.reticle = at.real()?,
            "howitzerfiringrate" => self.every_ms = Some(ms()?),
            "strafingincrement" => self.step = at.real()?,
            "howitzerfollowlag" => self.lag_ms = ms()?,
            "randomoffsetforhowitzer" => self.spread = at.real()?,
            _ => return Ok(false),
        }
        Ok(true)
    }
}
