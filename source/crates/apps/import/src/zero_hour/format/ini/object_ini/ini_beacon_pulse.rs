use crate::zero_hour::format::game_frames;
use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;

/// An object's `BeaconClientUpdate`, its radar's pulse, as its lines write it: the frames from
/// one pulse to the frame before the next, `RadarPulseFrequency`, and the frames a pulse lives,
/// `RadarPulseDuration`, each read in milliseconds and counted in frames rounded up, as
/// `parseDurationUnsignedInt` reads them. A negative time is `Range`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct IniBeaconPulse {
    pub(crate) between_frames: u32,
    pub(crate) life_frames: u32,
}

impl IniBeaconPulse {
    /// Reads a line of the module: whether it is one of its fields.
    #[expect(
        clippy::cast_sign_loss,
        reason = "the frames of a time of no sign, rounded up, have none"
    )]
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        let frames = |at: &IniLine<'_>| {
            let ms = u32::try_from(at.int()?).map_err(|_| IniError::Range { line: at.number })?;
            Ok::<_, IniError>((ms as f32 * game_frames::PER_MS).ceil() as u32)
        };
        match word {
            "radarpulsefrequency" => self.between_frames = frames(at)?,
            "radarpulseduration" => self.life_frames = frames(at)?,
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// The milliseconds from one pulse to the next: `BeaconClientUpdate::clientUpdate` pulses on
    /// the first frame past `between_frames` after the last, so each `between_frames` + 1 frames,
    /// rounded to the millisecond.
    #[expect(
        clippy::cast_sign_loss,
        reason = "the milliseconds of frames of no sign have none"
    )]
    pub(crate) fn every_ms(self) -> u32 {
        ((self.between_frames + 1) as f32 * 1000.0 / game_frames::PER_SECOND).round() as u32
    }

    /// The milliseconds a pulse lives, `life_frames` rounded to the millisecond.
    #[expect(
        clippy::cast_sign_loss,
        reason = "the milliseconds of frames of no sign have none"
    )]
    pub(crate) fn life_ms(self) -> u32 {
        (self.life_frames as f32 * 1000.0 / game_frames::PER_SECOND).round() as u32
    }
}

/// `BeaconClientUpdateModuleData`'s: a pulse after 30 frames, which lives 15.
impl Default for IniBeaconPulse {
    fn default() -> Self {
        Self {
            between_frames: 30,
            life_frames: 15,
        }
    }
}
