use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;

/// A `CountermeasuresBehavior`, an upgrade module: once its triggers are held, its object throws
/// `VolleySize` objects of `FlareTemplateName` a volley, `NumberOfVolleys` of them
/// `DelayBetweenVolleys` milliseconds apart, the first `ReactionLaunchLatency` after a missile it
/// drew, each missile fired at it drawn at `EvasionRate`, a percent as a fraction of 1, to turn
/// `MissileDecoyDelay` after it was fired; it reloads them after `ReloadTime` once spent, and at
/// its airfield. Its volley's spread, `VolleyArcAngle` and `VolleyVelocityFactor`, the import
/// does not read. Each number 0 by default, as `CountermeasuresBehaviorModuleData` starts.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct IniCountermeasures {
    pub(crate) flare: Option<String>,
    pub(crate) volley_size: i32,
    pub(crate) volleys: i32,
    pub(crate) between_ms: f32,
    pub(crate) reload_ms: f32,
    pub(crate) evasion: f32,
    pub(crate) decoy_delay_ms: f32,
    pub(crate) latency_ms: f32,
}

impl IniCountermeasures {
    /// Takes the module's line of `word`, a field it reads or another.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<(), IniError> {
        match word {
            "flaretemplatename" => self.flare = Some(at.value()?.to_owned()),
            "volleysize" => self.volley_size = at.int()?,
            "numberofvolleys" => self.volleys = at.int()?,
            "delaybetweenvolleys" => self.between_ms = at.real()?,
            "reloadtime" => self.reload_ms = at.real()?,
            "evasionrate" => self.evasion = at.real()? / 100.0,
            "missiledecoydelay" => self.decoy_delay_ms = at.real()?,
            "reactionlaunchlatency" => self.latency_ms = at.real()?,
            _ => {}
        }
        Ok(())
    }
}
