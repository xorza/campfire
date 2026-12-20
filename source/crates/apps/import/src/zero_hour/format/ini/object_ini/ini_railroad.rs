use crate::zero_hour::format::game_frames;
use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;

/// An object's `RailroadBehavior`, as its lines write it: whether it is an engine; its top speed
/// and the least speed it kills at, a frame; the shares of its speed it keeps a frame as it speeds
/// up, above 1, as it brakes and as it coasts; its wait at a station, in milliseconds; the
/// objects of the cars it makes when the map places none behind it, in their order; and the
/// sounds of its run, its whistle and its wheels over its rail's points. Its bounce sounds, its
/// whistle as it crashes into a unit, its wheels' volume by its speed and its crash's effect are
/// lost, and so is `RunningGarrisonSpeedMax`, as a unit boards a train at any speed it reaches it
/// at.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct IniRailroad {
    pub(crate) locomotive: bool,
    pub(crate) speed: f32,
    pub(crate) kill_speed: f32,
    pub(crate) acceleration: f32,
    pub(crate) braking: f32,
    pub(crate) friction: f32,
    pub(crate) wait_ms: f32,
    pub(crate) cars: Vec<String>,
    pub(crate) running: Option<String>,
    pub(crate) whistle: Option<String>,
    pub(crate) clack: Option<String>,
}

impl IniRailroad {
    /// Reads a line of the module: whether it is one of its fields.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        match word {
            "islocomotive" => self.locomotive = at.yes()?,
            "speedmax" => self.speed = at.real()?,
            "killspeedmin" => self.kill_speed = at.real()?,
            "acceleration" => self.acceleration = at.real()?,
            "braking" => self.braking = at.real()?,
            "friction" => self.friction = at.real()?,
            "waitatstationtime" => self.wait_ms = at.real()?,
            "carriagetemplatename" => self.cars.push(at.value()?.to_owned()),
            "runningsound" => self.running = Some(at.value()?.to_owned()),
            "whistlesound" => self.whistle = Some(at.value()?.to_owned()),
            "clicketyclacksound" => self.clack = Some(at.value()?.to_owned()),
            _ => return Ok(false),
        }
        Ok(true)
    }
}

/// `RailroadBehaviorModuleData`'s, its wait of 150 frames.
impl Default for IniRailroad {
    fn default() -> Self {
        Self {
            locomotive: false,
            speed: 4.0,
            kill_speed: 1.0,
            acceleration: 1.01,
            braking: 0.99,
            friction: 0.97,
            wait_ms: 150.0 * game_frames::SECONDS * 1000.0,
            cars: Vec::new(),
            running: None,
            whistle: None,
            clack: None,
        }
    }
}
