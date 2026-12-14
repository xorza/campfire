use crate::zero_hour::format::game_frames;
use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;
use crate::zero_hour::format::ini::radius_affects::RadiusAffects;

/// An object's `EMPUpdate`, as its lines write it: `StartFadeTime` after its object is made, each
/// object within `EffectRadius` of it, a vehicle, a structure or one whose spawns are its weapons,
/// is struck, an aircraft in the air killed unless `EMP_HARDENED`, a structure of no faction's
/// kind spared, an ally spared under a `DoesNotAffect` of allies, the player's own structures
/// under `DoesNotAffectMyOwnBuildings`, and every other disabled for `DisabledDuration`; its
/// object dies `Lifetime` after it is made, as `EMPUpdate::update` and `doDisableAttack` run.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct IniEmp {
    pub(crate) disabled_ms: f32,
    pub(crate) fade_ms: f32,
    pub(crate) life_ms: f32,
    pub(crate) radius: f32,
    pub(crate) rejects: RadiusAffects,
    pub(crate) spares_own_buildings: bool,
}

impl IniEmp {
    /// Reads a line of the module: whether it is one of its fields.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        match word {
            "disabledduration" => self.disabled_ms = at.real()?,
            "startfadetime" => self.fade_ms = at.real()?,
            "lifetime" => self.life_ms = at.real()?,
            "effectradius" => self.radius = at.real()?,
            "doesnotaffect" => at.set_flags(&mut self.rejects)?,
            "doesnotaffectmyownbuildings" => self.spares_own_buildings = at.yes()?,
            _ => return Ok(false),
        }
        Ok(true)
    }
}

impl Default for IniEmp {
    /// No disable, at once, for a frame, within 200, sparing nothing, as the game makes its
    /// module.
    fn default() -> Self {
        Self {
            disabled_ms: 0.0,
            fade_ms: 0.0,
            life_ms: 1.0 / game_frames::PER_MS,
            radius: 200.0,
            rejects: RadiusAffects::NONE,
            spares_own_buildings: false,
        }
    }
}
