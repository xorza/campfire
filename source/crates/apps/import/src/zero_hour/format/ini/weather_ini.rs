use campfire_client_files::{MapWeather, MapWeatherFields};
use campfire_values::PackagePath;

use crate::zero_hour::format::game_float;
use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::{BlockKinds, IniLine, IniText};

/// What the import reads of Zero Hour's `Weather` block (`WeatherSetting`): whether snow falls,
/// its flake's texture, the side of its box about the camera and its emitters a unit of it, its
/// speed, its sway's reach and its rate along the ground's `x` and `y`, and its point sprite's
/// size and least and most pixels. Its quads' size, of a `SnowPointSprites` of `No`, is not read
/// (02-engine-core.md, Weather falls about the camera).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct WeatherIni {
    pub(crate) snows: bool,
    pub(crate) texture: String,
    side: f32,
    density: f32,
    velocity: f32,
    amplitude: f32,
    frequency: [f32; 2],
    point_size: f32,
    point_px: [f32; 2],
}

impl Default for WeatherIni {
    /// The settings the game starts with, before a file gives any (`WeatherSetting`).
    fn default() -> Self {
        Self {
            snows: false,
            texture: "EXSnowFlake.tga".to_owned(),
            side: 200.0,
            density: 1.0,
            velocity: 4.0,
            amplitude: 5.0,
            frequency: [0.0533, 0.0275],
            point_size: 1.0,
            point_px: [0.0, 64.0],
        }
    }
}

impl WeatherIni {
    /// Reads one of the game's INI files, of `Weather` blocks alone, each field replacing its
    /// setting.
    pub(crate) fn read(&mut self, bytes: &[u8]) -> Result<(), IniError> {
        for block in IniText::of(bytes)
            .lines()
            .blocks(BlockKinds::One("weather"))
        {
            self.read_fields(&block?.fields)?;
        }
        Ok(())
    }

    /// These settings with those of each `Weather` block of a map's `map.ini`, as
    /// `INI::parseWeatherDefinition` overrides them, in the file's order.
    pub(crate) fn of_map(&self, bytes: &[u8]) -> Result<Self, IniError> {
        let mut settings = self.clone();
        let text = IniText::of(bytes);
        for fields in text.lines().found_blocks("weather") {
            settings.read_fields(&fields)?;
        }
        Ok(settings)
    }

    /// The weather its snow falls as, of the flake's texture `texture`, the game's units its
    /// meters, the ground's `y` the engine's `z`, its emitters' spacing a unit over their density;
    /// none of a number no weather holds.
    pub(crate) fn fall(&self, texture: PackagePath) -> Option<MapWeather> {
        let num = |value: f32| game_float::to_num(value).ok();
        let pair = |[x, y]: [f32; 2]| Some([num(x)?, num(y)?]);
        MapWeather::new(MapWeatherFields {
            texture,
            side_m: num(self.side)?,
            spacing_m: num(1.0 / self.density)?,
            speed_m_per_s: num(self.velocity)?,
            sway_m: num(self.amplitude)?,
            sway_per_m: pair(self.frequency)?,
            size: num(self.point_size)?,
            size_px: pair(self.point_px)?,
        })
        .ok()
    }

    /// Reads a block's `fields`, each replacing its setting.
    fn read_fields(&mut self, fields: &[IniLine<'_>]) -> Result<(), IniError> {
        for line in fields {
            match line.word() {
                "snowenabled" => self.snows = line.yes()?,
                "snowtexture" => line.value()?.clone_into(&mut self.texture),
                "snowboxdimensions" => self.side = line.real()?,
                "snowboxdensity" => self.density = line.real()?,
                "snowvelocity" => self.velocity = line.real()?,
                "snowamplitude" => self.amplitude = line.real()?,
                "snowfrequencyscalex" => self.frequency[0] = line.real()?,
                "snowfrequencyscaley" => self.frequency[1] = line.real()?,
                "snowpointsize" => self.point_size = line.real()?,
                "snowminpointsize" => self.point_px[0] = line.real()?,
                "snowmaxpointsize" => self.point_px[1] = line.real()?,
                _ => {}
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use campfire_math::Num;

    use super::*;

    #[test]
    fn a_map_s_weather_overrides_the_game_s_and_falls_in_meters() {
        let mut ini = WeatherIni::default();
        ini.read(
            b"Weather\n  SnowEnabled = no\n  SnowTexture = ExSnowFlake.tga\n  SnowVelocity = 4.0\n\
              SnowPointSprites = yes\nEnd\n",
        )
        .unwrap();
        let game = WeatherIni {
            texture: "ExSnowFlake.tga".to_owned(),
            ..WeatherIni::default()
        };
        assert_eq!(ini, game);
        // Bitter Winter's, after an object's block of a module of its own; a density of 2 puts
        // its emitters half a unit apart.
        let map = game
            .of_map(
                b"Object Tree\n  Behavior = Body ModuleTag_01\n    MaxHealth = 1\n  End\nEnd\n\
                  Weather\n  SnowEnabled = yes ; on\n  SnowTexture = ExSnowFlake1.tga\n\
                  SnowBoxDimensions = 100\n  SnowBoxDensity = 2\n  SnowFrequencyScaleX = 0.0533\n\
                  SnowFrequencyScaleY = 0.0275\n  SnowAmplitude = 4.0\n  SnowVelocity = 3.0\n\
                  SnowPointSize = .16\n  SnowMaxPointSize = 10.0\n  SnowMinPointSize = 1.0\nEnd\n",
            )
            .unwrap();
        assert!(map.snows);
        assert_eq!(map.texture, "ExSnowFlake1.tga");
        let texture = PackagePath::parse("client/textures/snow.ktx2").unwrap();
        let fall = map.fall(texture.clone()).unwrap();
        // Each number to its nearest step of 2⁻²⁴: the f32 of 0.0533 · 2²⁴ = 894,225.625 → 894,226.
        let num = |value: f32| game_float::to_num(value).unwrap();
        let expected = MapWeather::new(MapWeatherFields {
            texture,
            side_m: Num::int(100),
            spacing_m: Num::HALF,
            speed_m_per_s: Num::int(3),
            sway_m: Num::int(4),
            sway_per_m: [num(0.0533), num(0.0275)],
            size: num(0.16),
            size_px: [Num::ONE, Num::int(10)],
        })
        .unwrap();
        assert_eq!(fall, expected);
        assert_eq!(fall.sway_per_m()[0], Num::from_bits(894_226));
        // A map of no weather keeps the game's; a density of none falls as no weather.
        assert_eq!(game.of_map(b"WaterTransparency\nEnd\n"), Ok(game.clone()));
        let none = game
            .of_map(b"Weather\n  SnowBoxDensity = 0\nEnd\n")
            .unwrap();
        let texture = PackagePath::parse("client/textures/snow.ktx2").unwrap();
        assert_eq!(none.fall(texture), None);
        // The game's files hold its `Weather` alone.
        assert_eq!(
            WeatherIni::default().read(b"Water\nEnd\n"),
            Err(IniError::NotBlock { line: 1 })
        );
    }
}
