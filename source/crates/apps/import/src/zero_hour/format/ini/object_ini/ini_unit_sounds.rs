use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;

/// The audio events an object plays by what it does, each by its name, none where it names none:
/// its `SoundAmbient` and those of its damage, `SoundAmbientDamaged`, `SoundAmbientReallyDamaged`
/// and `SoundAmbientRubble`; its `SoundMoveStart` and `SoundMoveLoop`, and their `Damaged` ones;
/// and its `UnitSpecificSounds`' `TurretMoveLoop` and `Afterburner`. A field's `NoSound`, of either
/// case, clears it, as `INI::parseDynamicAudioEventRTS` does, and the block clears its own fields
/// as it opens, as `ThingTemplate::parsePerUnitSounds` does.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct IniUnitSounds {
    pub(crate) ambient: [Option<String>; 3],
    pub(crate) rubble: Option<String>,
    pub(crate) move_start: [Option<String>; 2],
    pub(crate) move_loop: [Option<String>; 2],
    pub(crate) turret: Option<String>,
    pub(crate) afterburner: Option<String>,
}

impl IniUnitSounds {
    /// Takes an object's field `word`; whether it was one.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        let field = match word {
            "soundambient" => &mut self.ambient[0],
            "soundambientdamaged" => &mut self.ambient[1],
            "soundambientreallydamaged" => &mut self.ambient[2],
            "soundambientrubble" => &mut self.rubble,
            "soundmovestart" => &mut self.move_start[0],
            "soundmovestartdamaged" => &mut self.move_start[1],
            "soundmoveloop" => &mut self.move_loop[0],
            "soundmoveloopdamaged" => &mut self.move_loop[1],
            _ => return Ok(false),
        };
        let name = at.value()?;
        *field = (!name.eq_ignore_ascii_case("nosound")).then(|| name.to_owned());
        Ok(true)
    }

    /// Clears the fields of its `UnitSpecificSounds` block, which opens.
    pub(crate) fn open_unit_specific(&mut self) {
        self.turret = None;
        self.afterburner = None;
    }

    /// Takes a line of its `UnitSpecificSounds` block, which names its event as it is, as
    /// `parseArbitrarySoundsIntoMap` does.
    pub(crate) fn unit_specific(&mut self, word: &str, at: &IniLine<'_>) -> Result<(), IniError> {
        let field = match word {
            "turretmoveloop" => &mut self.turret,
            "afterburner" => &mut self.afterburner,
            _ => return Ok(()),
        };
        *field = Some(at.value()?.to_owned());
        Ok(())
    }
}
