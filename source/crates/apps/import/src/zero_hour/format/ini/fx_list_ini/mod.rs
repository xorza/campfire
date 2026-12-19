use std::collections::BTreeMap;

use campfire_client_files::Spread;

use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::{IniBlock, IniLine, IniList, IniText};

/// The effect lists of Zero Hour's `FXList.ini` files, as `FXListStore` reads them: a name read
/// again replaces the list read before, as `parseFXListDefinition` clears it.
#[derive(Debug, Default)]
pub(crate) struct FxListIni {
    lists: BTreeMap<String, Vec<FxNugget>>,
}

/// A nugget of a list: a particle system it starts, the audio event a sound plays, by its `Name`
/// (`SoundFXNugget`), the kind of a shake of the view (`ViewShakeFXNugget`), a pulse of light
/// (`LightPulseFXNugget`), a scorch of the terrain (`TerrainScorchFXNugget`), a tracer
/// (`TracerFXNugget`), or a nugget of another kind, which the import does not read past its kind.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum FxNugget {
    ParticleSystem(ParticleNugget),
    Sound(String),
    Shake(ShakeKind),
    Pulse(PulseNugget),
    Scorch(ScorchNugget),
    Tracer(TracerNugget),
    Other(NuggetKind),
}

/// A kind of nugget past those the import reads (`TheFXListFieldParse`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum NuggetKind {
    RayEffect,
    FxListAtBonePos,
}

/// A tracer, each field as `TracerFXNugget` reads it, its default its constructor's: its
/// `Length`, 10, `Width`, 1, and `Color`, white, each channel a whole number from 0 to 255; its
/// `Speed` in units a second, 0 for its weapon's; its `DecayAt`, 1, the share of its flight it
/// fades over; and its `Probability`, 1. Its `TracerName` and `BoneName` it reads and the game
/// draws no differently by.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct TracerNugget {
    pub(crate) length: f32,
    pub(crate) width: f32,
    pub(crate) color: [u8; 3],
    pub(crate) speed: f32,
    pub(crate) decay: f32,
    pub(crate) probability: f32,
}

/// A scorch of the terrain: its `Type`, `Random` by default, and its `Radius`, 0 by default.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ScorchNugget {
    pub(crate) kind: ScorchKind,
    pub(crate) radius: f32,
}

/// A scorch's `Type` (`Scorches`): one of the four scorches, the shadow's mark, or one of the
/// four drawn at random.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum ScorchKind {
    Scorch1,
    Scorch2,
    Scorch3,
    Scorch4,
    Shadow,
    Random,
}

/// A shake's `Type` (`View::CameraShakeType`), `Normal` by default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum ShakeKind {
    Subtle,
    Normal,
    Strong,
    Severe,
    CineExtreme,
    CineInsane,
}

/// A pulse of light, each field as `LightPulseFXNugget::parse` reads it: its color, each channel
/// a whole number from 0 to 255; its `Radius`, in world units; its `RadiusAsPercentOfObjectSize`,
/// a share; and its `IncreaseTime` and `DecreaseTime` in milliseconds, which the game turns into
/// frames. Each is 0 by default.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PulseNugget {
    pub(crate) color: [u8; 3],
    pub(crate) radius: f32,
    pub(crate) of_size: f32,
    pub(crate) increase_ms: u32,
    pub(crate) decrease_ms: u32,
}

/// A particle system nugget, each field as `ParticleSystemFXNugget::parse` reads it: `Offset` in
/// world units on the game's axes, `z` up; `Radius`, `Height` and `InitialDelay`, in
/// milliseconds, none for the game's −1, random variables; the rotations in radians.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ParticleNugget {
    pub(crate) name: String,
    pub(crate) count: i32,
    pub(crate) offset: [f32; 3],
    pub(crate) radius: Spread,
    pub(crate) height: Spread,
    pub(crate) delay: Spread,
    pub(crate) rotate: [f32; 3],
    pub(crate) orient_to_object: bool,
    pub(crate) ricochet: bool,
    pub(crate) attach_to_object: bool,
    pub(crate) at_ground: bool,
    pub(crate) callers_radius: bool,
}

impl FxListIni {
    /// Reads one INI file of `FXList` blocks, each of nuggets, each a block of its own up to its
    /// `End`.
    pub(crate) fn read(&mut self, bytes: &[u8]) -> Result<(), IniError> {
        let text = IniText::of(bytes);
        let lines = text.lines();
        for list in lines.lists("fxlist", |_| false) {
            let IniList { name, nuggets } = list?;
            let nuggets = nuggets.iter().map(FxNugget::of);
            self.lists
                .insert(name.to_owned(), nuggets.collect::<Result<_, _>>()?);
        }
        Ok(())
    }

    /// Its lists' nuggets, by the lists' names.
    pub(crate) const fn lists(&self) -> &BTreeMap<String, Vec<FxNugget>> {
        &self.lists
    }
}

impl FxNugget {
    /// The nugget of `block`, by its head word: a particle system's, each of its fields set; a
    /// sound's, of its `Name`; or one of another kind, whose fields the import skips. A head of
    /// no kind of nugget is an error.
    fn of(block: &IniBlock<'_>) -> Result<Self, IniError> {
        let other = match block.head.word() {
            "particlesystem" => {
                let mut particles = ParticleNugget::new();
                for line in &block.fields {
                    particles.set(line)?;
                }
                return Ok(Self::ParticleSystem(particles));
            }
            "sound" => {
                let mut name = String::new();
                for line in block.fields.iter().filter(|line| line.word() == "name") {
                    line.value()?.clone_into(&mut name);
                }
                return Ok(Self::Sound(name));
            }
            "viewshake" => {
                let mut kind = ShakeKind::Normal;
                for line in &block.fields {
                    match line.word() {
                        "type" => kind = line.listed(ShakeKind::NAMES)?,
                        _ => return Err(IniError::NotListed { line: line.number }),
                    }
                }
                return Ok(Self::Shake(kind));
            }
            "lightpulse" => {
                let mut pulse = PulseNugget::default();
                for line in &block.fields {
                    pulse.set(line)?;
                }
                return Ok(Self::Pulse(pulse));
            }
            "terrainscorch" => {
                let mut scorch = ScorchNugget {
                    kind: ScorchKind::Random,
                    radius: 0.0,
                };
                for line in &block.fields {
                    match line.word() {
                        "type" => scorch.kind = line.listed(ScorchKind::NAMES)?,
                        "radius" => scorch.radius = line.real()?,
                        _ => return Err(IniError::NotListed { line: line.number }),
                    }
                }
                return Ok(Self::Scorch(scorch));
            }
            "tracer" => {
                let mut tracer = TracerNugget::default();
                for line in &block.fields {
                    tracer.set(line)?;
                }
                return Ok(Self::Tracer(tracer));
            }
            "rayeffect" => NuggetKind::RayEffect,
            "fxlistatbonepos" => NuggetKind::FxListAtBonePos,
            _ => {
                let line = block.head.number;
                return Err(IniError::NotBlock { line });
            }
        };
        Ok(Self::Other(other))
    }
}

impl ShakeKind {
    /// Each kind, in the order of its number (`CameraShakeType`).
    pub(crate) const ALL: [Self; 6] = [
        Self::Subtle,
        Self::Normal,
        Self::Strong,
        Self::Severe,
        Self::CineExtreme,
        Self::CineInsane,
    ];

    /// Each kind by its name (`parseShakeType`).
    const NAMES: &[(&str, Self)] = &[
        ("SUBTLE", Self::Subtle),
        ("NORMAL", Self::Normal),
        ("STRONG", Self::Strong),
        ("SEVERE", Self::Severe),
        ("CINE_EXTREME", Self::CineExtreme),
        ("CINE_INSANE", Self::CineInsane),
    ];
}

impl ScorchKind {
    /// Each kind by its name (`parseScorchType`).
    const NAMES: &[(&str, Self)] = &[
        ("SCORCH_1", Self::Scorch1),
        ("SCORCH_2", Self::Scorch2),
        ("SCORCH_3", Self::Scorch3),
        ("SCORCH_4", Self::Scorch4),
        ("SHADOW_SCORCH", Self::Shadow),
        ("RANDOM", Self::Random),
    ];
}

impl Default for TracerNugget {
    /// A tracer before its block sets it (its constructor).
    fn default() -> Self {
        Self {
            length: 10.0,
            width: 1.0,
            color: [u8::MAX; 3],
            speed: 0.0,
            decay: 1.0,
            probability: 1.0,
        }
    }
}

impl TracerNugget {
    /// Sets the field `line` names; one it does not name is an error, as the game's table
    /// refuses it.
    fn set(&mut self, line: &IniLine<'_>) -> Result<(), IniError> {
        match line.word() {
            "tracername" | "bonename" => {}
            "speed" => self.speed = line.real()?,
            "decayat" => self.decay = line.real()?,
            "length" => self.length = line.real()?,
            "width" => self.width = line.real()?,
            "color" => self.color = line.rgb()?,
            "probability" => self.probability = line.real()?,
            _ => return Err(IniError::NotListed { line: line.number }),
        }
        Ok(())
    }
}

impl Default for PulseNugget {
    /// A pulse before its block sets it: black, of no radius and no time (its constructor).
    fn default() -> Self {
        Self {
            color: [0; 3],
            radius: 0.0,
            of_size: 0.0,
            increase_ms: 0,
            decrease_ms: 0,
        }
    }
}

impl PulseNugget {
    /// Sets the field `line` names; one it does not name is an error, as the game's table
    /// refuses it.
    fn set(&mut self, line: &IniLine<'_>) -> Result<(), IniError> {
        let ms = |line: &IniLine<'_>| {
            u32::try_from(line.int()?).map_err(|_| IniError::Range { line: line.number })
        };
        match line.word() {
            "color" => self.color = line.rgb()?,
            "radius" => self.radius = line.real()?,
            "radiusaspercentofobjectsize" => self.of_size = line.percent()?,
            "increasetime" => self.increase_ms = ms(line)?,
            "decreasetime" => self.decrease_ms = ms(line)?,
            _ => return Err(IniError::NotListed { line: line.number }),
        }
        Ok(())
    }
}

impl ParticleNugget {
    /// A nugget's fields before its block sets them (its constructor): a count of 1, no delay,
    /// the rest 0.
    const fn new() -> Self {
        Self {
            name: String::new(),
            count: 1,
            offset: [0.0; 3],
            radius: Spread::ZERO,
            height: Spread::ZERO,
            delay: Spread::of(-1.0),
            rotate: [0.0; 3],
            orient_to_object: false,
            ricochet: false,
            attach_to_object: false,
            at_ground: false,
            callers_radius: false,
        }
    }

    /// Sets the field `line` names; one it does not name is an error, as the game's table
    /// refuses it.
    fn set(&mut self, line: &IniLine<'_>) -> Result<(), IniError> {
        match line.word() {
            "name" => line.value()?.clone_into(&mut self.name),
            "count" => self.count = line.int()?,
            "offset" => self.offset = line.coord(["X", "Y", "Z"])?,
            "radius" => self.radius = line.random()?,
            "height" => self.height = line.random()?,
            "initialdelay" => self.delay = line.random()?,
            "rotatex" => self.rotate[0] = line.real()?.to_radians(),
            "rotatey" => self.rotate[1] = line.real()?.to_radians(),
            "rotatez" => self.rotate[2] = line.real()?.to_radians(),
            "orienttoobject" => self.orient_to_object = line.yes()?,
            "ricochet" => self.ricochet = line.yes()?,
            "attachtoobject" => self.attach_to_object = line.yes()?,
            "createatgroundheight" => self.at_ground = line.yes()?,
            "usecallersradius" => self.callers_radius = line.yes()?,
            _ => return Err(IniError::NotListed { line: line.number }),
        }
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod samples {
    /// A tank's hit, of a smoke trail twice, delayed, and a sound; a list of a sound alone; and
    /// the hit again, which replaces the first.
    pub(crate) const FX_LISTS: &str = "FXList FX_TankHit
  ParticleSystem
    Name = SmokeTrail
    Count = 3
    Offset = X:1.0 Y:2.0 Z:3.0
    Radius = 0 5
    Height = 1 2
    InitialDelay = 100 200
    RotateZ = 90
    OrientToObject = Yes
    CreateAtGroundHeight = Yes
  End
  Sound
    Name = ExplosionSmall
  End
End
FXList FX_Quiet
  Sound
    Name = Hush
  End
End
FXList FX_TankHit
  ParticleSystem
    Name = Spark
  End
  ViewShake
    Type = SUBTLE
  End
  ParticleSystem
    Name = SmokeTrail
    Count = 2
    Radius = 0 3
    InitialDelay = 100 200
  End
End
";
}

#[cfg(test)]
mod tests;
