use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;
use crate::zero_hour::format::ini::object_ini::object_kinds::{KindMask, ObjectKinds};

/// An object's `SpyVisionUpdate`, an upgrade module, as its lines write it: whether its triggers
/// turn it on, `NeedsUpgrade`, else its object's `SpyVisionSpecialPower` does; whether it turns
/// itself on again, `SelfPowered`; how long it stays on, `SelfPoweredDuration`, for good at 0,
/// and off before it turns itself on again, `SelfPoweredInterval`, each in milliseconds, 0 by
/// default; and the kinds of the enemy units it spies on, `SpyOnKindof`, every kind by default
/// (`SpyVisionUpdateModuleData`).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct IniSpyVision {
    pub(crate) needs_upgrade: bool,
    pub(crate) self_powered: bool,
    pub(crate) duration_ms: f32,
    pub(crate) interval_ms: f32,
    pub(crate) kinds: KindMask,
}

impl Default for IniSpyVision {
    fn default() -> Self {
        Self {
            needs_upgrade: false,
            self_powered: false,
            duration_ms: 0.0,
            interval_ms: 0.0,
            kinds: KindMask::of(ObjectKinds::EVERY),
        }
    }
}

impl IniSpyVision {
    /// Takes the module's line of `word`, a field it reads or another.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<(), IniError> {
        match word {
            "needsupgrade" => self.needs_upgrade = at.yes()?,
            "selfpowered" => self.self_powered = at.yes()?,
            "selfpoweredduration" => self.duration_ms = at.real()?,
            "selfpoweredinterval" => self.interval_ms = at.real()?,
            "spyonkindof" => self.kinds.set_by(at)?,
            _ => {}
        }
        Ok(())
    }
}
