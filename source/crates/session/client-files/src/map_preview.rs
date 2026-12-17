use std::num::NonZeroU32;

use campfire_common::MapName;
use campfire_values::{PackagePath, TextId};
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};

use crate::client_file::{ClientFile, ClientFormat};
use crate::client_path;
use crate::error::MapPreviewError;

/// A map's `client/maps/<name>/preview.toml`, what the shell's match setup shows of it: its name;
/// its width and its height, by whose ratio its picture is fitted; its picture, a texture of the
/// whole map, its north up, none for a map of none; and each of its starts, from the first, its
/// share of the picture from its left and from its top. A map of no file is none a setup offers
/// (02-engine-core.md, A map's preview is the import's).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MapPreview {
    name: TextId,
    size: [NonZeroU32; 2],
    #[serde(skip_serializing_if = "Option::is_none")]
    picture: Option<PackagePath>,
    starts: Vec<[f32; 2]>,
}

impl MapPreview {
    /// The preview of the map of the text `name`, `size` wide and high, of `picture` and
    /// `starts`; an error for a map of no start, or a start off its picture.
    pub fn new(
        name: TextId,
        size: [NonZeroU32; 2],
        picture: Option<PackagePath>,
        starts: Vec<[f32; 2]>,
    ) -> Result<Self, MapPreviewError> {
        if starts.is_empty() {
            return Err(MapPreviewError::NoStart);
        }
        let on = |start: &[f32; 2]| start.iter().all(|share| (0.0..=1.0).contains(share));
        if let Some(off) = starts.iter().position(|start| !on(start)) {
            return Err(MapPreviewError::StartOff(off + 1));
        }
        Ok(Self {
            name,
            size,
            picture,
            starts,
        })
    }

    pub const fn name(&self) -> &TextId {
        &self.name
    }

    pub const fn size(&self) -> [NonZeroU32; 2] {
        self.size
    }

    pub const fn picture(&self) -> Option<&PackagePath> {
        self.picture.as_ref()
    }

    /// Its starts, as many as the players it holds, one at least.
    pub fn starts(&self) -> &[[f32; 2]] {
        &self.starts
    }

    /// The file of the map `map`.
    pub fn path(map: &MapName) -> PackagePath {
        client_path::of_map(map, "preview.toml")
    }
}

/// A package's file is untrusted, so a preview `new` refuses fails to read.
impl<'de> Deserialize<'de> for MapPreview {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Debug, Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Fields {
            name: TextId,
            size: [NonZeroU32; 2],
            #[serde(default)]
            picture: Option<PackagePath>,
            starts: Vec<[f32; 2]>,
        }
        let Fields {
            name,
            size,
            picture,
            starts,
        } = Fields::deserialize(deserializer)?;
        Self::new(name, size, picture, starts).map_err(D::Error::custom)
    }
}

impl ClientFile for MapPreview {
    const FORMAT: ClientFormat = ClientFormat::Toml;
}

#[cfg(test)]
mod tests {
    use campfire_codec::Toml;

    use super::*;

    #[test]
    fn a_preview_holds_its_starts_on_its_picture_and_reads_as_it_writes() {
        let name = TextId::new("map-arena").unwrap();
        let size = [200, 270].map(|edge| NonZeroU32::new(edge).unwrap());
        let picture = PackagePath::parse("client/arena.ktx2").unwrap();
        let of = |picture: Option<PackagePath>, starts: &[[f32; 2]]| {
            MapPreview::new(name.clone(), size, picture, starts.to_vec())
        };
        let preview = of(Some(picture), &[[0.25, 0.75], [1.0, 0.0]]).unwrap();
        let text = Toml::write(&preview);
        assert_eq!(
            text,
            "name = \"map-arena\"\nsize = [200, 270]\npicture = \"client/arena.ktx2\"\n\
             starts = [[0.25, 0.75], [1.0, 0.0]]\n"
        );
        assert_eq!(Toml::parse::<MapPreview>(&text).unwrap(), preview);
        assert_eq!(of(None, &[]).unwrap_err(), MapPreviewError::NoStart);
        assert_eq!(
            of(None, &[[0.5, 0.5], [0.5, 1.5]]).unwrap_err(),
            MapPreviewError::StartOff(2)
        );
        assert_eq!(
            of(None, &[[f32::NAN, 0.5]]).unwrap_err(),
            MapPreviewError::StartOff(1)
        );
        let refused = "name = \"map-arena\"\nsize = [200, 270]\nstarts = []\n";
        assert!(Toml::parse::<MapPreview>(refused).is_err());
        let map = MapName::parse("arena").unwrap();
        assert_eq!(
            MapPreview::path(&map).as_str(),
            "client/maps/arena/preview.toml"
        );
    }
}
