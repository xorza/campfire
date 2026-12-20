use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::{BlockKinds, IniLine, IniText};
use crate::zero_hour::format::map::time_of_day::TimeOfDay;

/// What the import reads of Zero Hour's `Water.ini` files: each time of day's `WaterSet`
/// `DiffuseColor`, red, green, blue and alpha, as `INI::parseWaterSettingDefinition` reads it,
/// 0 of a time no set gives, and the `WaterTransparency` block.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct WaterIni {
    pub(crate) diffuse: [[u8; 4]; 4],
    pub(crate) transparency: WaterTransparency,
}

/// The `WaterTransparency` block (`WaterTransparencySetting`): the depth over which a shore
/// fades, the least opacity of the water, the standing water's color, red, green and blue, its
/// texture's name, and the names of the pictures of the sky's box, of its north, east, south, west
/// and top.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct WaterTransparency {
    pub(crate) depth: f32,
    pub(crate) min_opacity: f32,
    pub(crate) color: [u8; 3],
    pub(crate) texture: String,
    pub(crate) sky: [String; 5],
}

impl Default for WaterTransparency {
    /// The settings the game starts with, before a file gives any.
    fn default() -> Self {
        Self {
            depth: 3.0,
            min_opacity: 1.0,
            color: [255; 3],
            texture: "TWWater01.tga".to_owned(),
            sky: [
                "TSMorningN.tga",
                "TSMorningE.tga",
                "TSMorningS.tga",
                "TSMorningW.tga",
                "TSMorningT.tga",
            ]
            .map(str::to_owned),
        }
    }
}

impl WaterIni {
    /// Reads one INI file: a `WaterSet`'s color replacing its time's, a set of `NONE` the game
    /// reads and draws by no time, and its `WaterTransparency` fields replacing those read before;
    /// its other blocks it passes over.
    pub(crate) fn read(&mut self, bytes: &[u8]) -> Result<(), IniError> {
        for block in IniText::of(bytes).lines().blocks(BlockKinds::Any) {
            let block = block?;
            match block.head.word() {
                "waterset" => {
                    let name = block.name()?;
                    let time = (TimeOfDay::ALL.iter())
                        .find(|time| time.name().eq_ignore_ascii_case(name))
                        .copied();
                    if time.is_none() && !name.eq_ignore_ascii_case("none") {
                        return Err(IniError::NotListed {
                            line: block.head.number,
                        });
                    }
                    for line in &block.fields {
                        if line.word() == "diffusecolor" {
                            let color = line.color_int()?;
                            if let Some(time) = time {
                                self.diffuse[time.index()] = color;
                            }
                        }
                    }
                }
                "watertransparency" => self.transparency.read_fields(&block.fields)?,
                _ => {}
            }
        }
        Ok(())
    }
}

impl WaterTransparency {
    /// These settings with those of each `WaterTransparency` block of a map's `map.ini`, as
    /// `INI::parseWaterTransparencyDefinition` overrides them, in the file's order.
    pub(crate) fn of_map(&self, bytes: &[u8]) -> Result<Self, IniError> {
        let mut settings = self.clone();
        let text = IniText::of(bytes);
        for fields in text.lines().found_blocks("watertransparency") {
            settings.read_fields(&fields)?;
        }
        Ok(settings)
    }

    /// Reads a block's `fields`, each replacing its setting.
    fn read_fields(&mut self, fields: &[IniLine<'_>]) -> Result<(), IniError> {
        for line in fields {
            match line.word() {
                "transparentwaterdepth" => self.depth = line.real()?,
                "transparentwaterminopacity" => self.min_opacity = line.real()?,
                "standingwatercolor" => self.color = line.rgb()?,
                "standingwatertexture" => line.value()?.clone_into(&mut self.texture),
                "skyboxtexturen" => line.value()?.clone_into(&mut self.sky[0]),
                "skyboxtexturee" => line.value()?.clone_into(&mut self.sky[1]),
                "skyboxtextures" => line.value()?.clone_into(&mut self.sky[2]),
                "skyboxtexturew" => line.value()?.clone_into(&mut self.sky[3]),
                "skyboxtexturet" => line.value()?.clone_into(&mut self.sky[4]),
                _ => {}
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_water_set_gives_its_time_s_color_and_a_map_overrides_the_transparency() {
        let mut ini = WaterIni::default();
        ini.read(
            b"WaterSet NONE\n  DiffuseColor = R:1 G:2 B:3 A:4\nEnd\n\
              WaterSet evening\n  SkyTexture = TSCloudSun.tga\n  DiffuseColor = R:225 G:200 B:175 A:128\nEnd\n\
              WaterTransparency\n  TransparentWaterDepth = 2.5\n  StandingWaterTexture = Pond.tga\nEnd\n",
        )
        .unwrap();
        // The evening, the third; the set of `NONE` read and kept by no time.
        let mut diffuse = [[0; 4]; 4];
        diffuse[2] = [225, 200, 175, 128];
        assert_eq!(ini.diffuse, diffuse);
        let read = WaterTransparency {
            depth: 2.5,
            min_opacity: 1.0,
            color: [255; 3],
            texture: "Pond.tga".to_owned(),
            ..WaterTransparency::default()
        };
        assert_eq!(ini.transparency, read);
        // A map's block, after an object's of a module of its own, overrides what it gives.
        let map = read
            .of_map(
                b"Object Tank\n  Behavior = Body ModuleTag_01\n    MaxHealth = 1\n  End\nEnd\n\
                  WaterTransparency\n  TransparentWaterMinOpacity = 0.6\n  StandingWaterColor = R:85 G:85 B:100\n  SkyboxTextureN = MoonN.tga\n  SkyboxTextureE = MoonE.tga\n  SkyboxTextureS = MoonS.tga\n  SkyboxTextureW = MoonW.tga\n  SkyboxTextureT = MoonT.tga\nEnd\n",
            )
            .unwrap();
        assert_eq!(
            map,
            WaterTransparency {
                min_opacity: 0.6,
                color: [85, 85, 100],
                sky: [
                    "MoonN.tga",
                    "MoonE.tga",
                    "MoonS.tga",
                    "MoonW.tga",
                    "MoonT.tga"
                ]
                .map(str::to_owned),
                ..read.clone()
            }
        );
        assert_eq!(
            read.of_map(b"Weather\n  SnowEnabled = Yes\nEnd\n"),
            Ok(read)
        );
        // A set of a time the game does not know is refused.
        assert_eq!(
            WaterIni::default().read(b"WaterSet DUSK\nEnd\n"),
            Err(IniError::NotListed { line: 1 })
        );
    }
}
