use campfire_common::MapName;
use campfire_values::PackagePath;
use serde::{Deserialize, Serialize};

use crate::client_file::{ClientFile, ClientFormat};
use crate::client_path;

/// A map's colors, `client/maps/<name>/colors.toml`, none for a map of none: the color each of
/// the players it declares wears, by its place among them, in sRGB of 8 bits a channel, whatever
/// it picks (campaign.md, A map's player wears its side's color).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapColors {
    pub players: Vec<[u8; 3]>,
}

impl MapColors {
    /// The file of the map `map`.
    pub fn path(map: &MapName) -> PackagePath {
        client_path::of_map(map, "colors.toml")
    }
}

impl ClientFile for MapColors {
    const FORMAT: ClientFormat = ClientFormat::Toml;
}

#[cfg(test)]
mod tests {
    use campfire_codec::Toml;

    use super::*;

    #[test]
    fn a_map_gives_each_player_a_color_by_its_place() {
        let text = "players = [[0, 0, 255], [255, 255, 255]]\n";
        let colors = Toml::parse::<MapColors>(text).unwrap();
        assert_eq!(colors.players, [[0, 0, 255], [255, 255, 255]]);
        assert_eq!(Toml::write(&colors), text);
        assert_eq!(
            MapColors::path(&MapName::parse("md_usa01").unwrap()),
            PackagePath::parse("client/maps/md_usa01/colors.toml").unwrap()
        );
    }
}
