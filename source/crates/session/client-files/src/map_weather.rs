use campfire_common::MapName;
use campfire_math::Num;
use campfire_values::PackagePath;
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};

use crate::client_file::{ClientFile, ClientFormat};
use crate::client_path;
use crate::error::MapWeatherError;

/// A map's weather, `client/maps/<name>/weather.toml`, none for a map of none (12-client.md,
/// Weather falls about the camera): flakes of its texture, one in each column of a lattice of its
/// spacing on the ground's plane within a box of its side about the camera, each falling at its
/// speed from a height of its column's, then from the box's top again, swaying along each of the
/// plane's axes by a sine of its height at its rate, radians a meter, of its sway's reach; each
/// facing the camera, as many pixels high as the view's height in pixels times its size over its
/// distance from the eye, held within its pixels' least and most, as a point sprite is sized.
/// A file of a side, spacing or speed of none or less, a sway or a size below 0, least pixels
/// below 0 or past most, or past `MapWeather::HALF_COLUMNS` columns each way of its middle fails
/// to read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MapWeather {
    texture: PackagePath,
    side_m: Num,
    spacing_m: Num,
    speed_m_per_s: Num,
    sway_m: Num,
    sway_per_m: [Num; 2],
    size: Num,
    size_px: [Num; 2],
}

/// What a map's weather is made of, unchecked; `MapWeather::new` checks it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapWeatherFields {
    pub texture: PackagePath,
    pub side_m: Num,
    pub spacing_m: Num,
    pub speed_m_per_s: Num,
    pub sway_m: Num,
    pub sway_per_m: [Num; 2],
    pub size: Num,
    pub size_px: [Num; 2],
}

impl MapWeather {
    /// The most columns of flakes on each side of the box's middle along each axis, so its box
    /// holds at most 512 × 512 flakes.
    pub const HALF_COLUMNS: u16 = 256;

    /// The weather of `fields`, refused of a side, spacing or speed of none or less, a sway or a size below 0, least pixels below 0 or past most, or a box of
    /// more columns than `HALF_COLUMNS` on each side of its middle.
    pub fn new(fields: MapWeatherFields) -> Result<Self, MapWeatherError> {
        let MapWeatherFields {
            texture,
            side_m,
            spacing_m,
            speed_m_per_s,
            sway_m,
            sway_per_m,
            size,
            size_px,
        } = fields;
        if [side_m, spacing_m, speed_m_per_s]
            .into_iter()
            .any(|value| value <= Num::ZERO)
        {
            return Err(MapWeatherError::NotPositive);
        }
        if sway_m < Num::ZERO || size < Num::ZERO {
            return Err(MapWeatherError::Negative);
        }
        let [least, most] = size_px;
        if least < Num::ZERO || least > most {
            return Err(MapWeatherError::Pixels);
        }
        // Past 256 columns each way when the side is twice 257 spacings or more.
        let past = spacing_m.checked_mul_int(2 * i64::from(Self::HALF_COLUMNS + 1));
        if past.is_some_and(|past| side_m >= past) {
            return Err(MapWeatherError::Columns);
        }
        Ok(Self {
            texture,
            side_m,
            spacing_m,
            speed_m_per_s,
            sway_m,
            sway_per_m,
            size,
            size_px,
        })
    }

    pub const fn texture(&self) -> &PackagePath {
        &self.texture
    }

    /// The side of its box, which is as high as it is wide.
    pub const fn side_m(&self) -> Num {
        self.side_m
    }

    pub const fn spacing_m(&self) -> Num {
        self.spacing_m
    }

    pub const fn speed_m_per_s(&self) -> Num {
        self.speed_m_per_s
    }

    /// How far a flake sways each way of its column.
    pub const fn sway_m(&self) -> Num {
        self.sway_m
    }

    /// The radians of its sway along the ground's `x` and its `z` for each meter of a flake's
    /// height.
    pub const fn sway_per_m(&self) -> [Num; 2] {
        self.sway_per_m
    }

    /// A flake's height on the screen over the view's, times its distance from the eye in meters.
    pub const fn size(&self) -> Num {
        self.size
    }

    /// A flake's least and most height on the screen, in pixels.
    pub const fn size_px(&self) -> [Num; 2] {
        self.size_px
    }

    /// The file of the map `map`.
    pub fn path(map: &MapName) -> PackagePath {
        client_path::of_map(map, "weather.toml")
    }
}

/// A package's file is untrusted, so a weather `new` refuses fails to read.
impl<'de> Deserialize<'de> for MapWeather {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::new(MapWeatherFields::deserialize(deserializer)?).map_err(D::Error::custom)
    }
}

impl ClientFile for MapWeather {
    const FORMAT: ClientFormat = ClientFormat::Toml;
}

#[cfg(test)]
mod tests {
    use campfire_codec::Toml;

    use super::*;

    /// A snow of Bitter Winter's box, speed and sway, its rates and its size of quarters.
    fn snow() -> MapWeatherFields {
        MapWeatherFields {
            texture: PackagePath::parse("client/textures/art/textures/exsnowflake1.ktx2").unwrap(),
            side_m: Num::int(100),
            spacing_m: Num::ONE,
            speed_m_per_s: Num::int(3),
            sway_m: Num::int(4),
            sway_per_m: [Num::QUARTER, Num::HALF],
            size: Num::QUARTER,
            size_px: [Num::ZERO, Num::int(10)],
        }
    }

    #[test]
    fn weather_reads_only_of_positive_numbers_and_a_bounded_box() {
        let weather = MapWeather::new(snow()).unwrap();
        assert_eq!(
            Toml::parse::<MapWeather>(&Toml::write(&weather)).unwrap(),
            weather
        );
        let refused = |change: fn(&mut MapWeatherFields)| {
            let mut fields = snow();
            change(&mut fields);
            MapWeather::new(fields).unwrap_err()
        };
        assert_eq!(
            refused(|fields| fields.side_m = Num::ZERO),
            MapWeatherError::NotPositive
        );
        assert_eq!(
            refused(|fields| fields.spacing_m = -Num::ONE),
            MapWeatherError::NotPositive
        );
        assert_eq!(
            refused(|fields| fields.speed_m_per_s = Num::ZERO),
            MapWeatherError::NotPositive
        );
        assert_eq!(
            refused(|fields| fields.sway_m = -Num::HALF),
            MapWeatherError::Negative
        );
        assert_eq!(
            refused(|fields| fields.size = -Num::QUARTER),
            MapWeatherError::Negative
        );
        assert_eq!(
            refused(|fields| fields.size_px = [Num::int(11), Num::int(10)]),
            MapWeatherError::Pixels
        );
        assert_eq!(
            refused(|fields| fields.size_px = [-Num::ONE, Num::int(10)]),
            MapWeatherError::Pixels
        );
        // A side of 514 spacings holds 257 columns each way of its middle, past 256; of a step
        // less, 256 and a share, within them, as a sway of none and least pixels as many as most.
        assert_eq!(
            refused(|fields| fields.side_m = Num::int(514)),
            MapWeatherError::Columns
        );
        let mut fields = snow();
        fields.side_m = Num::from_bits(Num::int(514).to_bits() - 1);
        fields.sway_m = Num::ZERO;
        fields.size_px = [Num::int(10); 2];
        assert!(MapWeather::new(fields).is_ok());
        // A file's are checked too.
        let text = Toml::write(&weather).replace("speed_m_per_s = \"3\"", "speed_m_per_s = 0");
        let refused = Toml::parse::<MapWeather>(&text).unwrap_err();
        assert_eq!(
            refused.message(),
            "its side, spacing or speed is none or less"
        );
    }
}
