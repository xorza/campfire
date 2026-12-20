use campfire_common::MapName;
use campfire_values::PackagePath;
use serde::{Deserialize, Serialize};

use crate::client_file::{ClientFile, ClientFormat};
use crate::client_path;

/// A map's sky, `client/maps/<name>/sky.toml`, none for a map of none: its cube of six pictures, a
/// KTX2 file of `ImageShape::Cube` (02-engine-core.md, A map's sky is a cube of six pictures).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapSky {
    pub image: PackagePath,
}

impl MapSky {
    /// The file of the map `map`.
    pub fn path(map: &MapName) -> PackagePath {
        client_path::of_map(map, "sky.toml")
    }
}

impl ClientFile for MapSky {
    const FORMAT: ClientFormat = ClientFormat::Toml;
}
