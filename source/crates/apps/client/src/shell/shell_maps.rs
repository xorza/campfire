use bevy::ecs::resource::Resource;
use campfire_client_files::MapPreview;
use campfire_common::MapName;
use campfire_package::{ModeRead, ShownText, Texts};

use crate::error::ShellLoadError;
use crate::shell::shell_file;

/// The maps a match's setup offers, one at least, those of the fewest players first, then by the
/// name they show, each of a preview (02-engine-core.md, A map's preview is the import's).
#[derive(Resource, Debug)]
pub(crate) struct ShellMaps(Vec<ShellMap>);

/// A map of the mode: its name in the package; the name it shows, with the most players it holds;
/// and its preview.
#[derive(Debug)]
pub(crate) struct ShellMap {
    pub(crate) name: MapName,
    pub(crate) shown: String,
    pub(crate) preview: MapPreview,
}

impl ShellMaps {
    /// The maps of `mode` that have a preview, their names of `texts`; an error for a preview that
    /// does not read, or for a mode of none.
    pub(crate) fn of(mode: &ModeRead, texts: &Texts) -> Result<Self, ShellLoadError> {
        let names = (mode.maps()).map_err(|error| ShellLoadError::Maps(Box::new(error)))?;
        let package = mode.mode().package;
        let header = &package.header;
        let mut maps = Vec::with_capacity(names.len());
        for name in names {
            let path = MapPreview::path(&name);
            if !package.files.index().paths().any(|held| *held == path) {
                continue;
            }
            let preview: MapPreview = shell_file::read(&package.files, &path)?;
            let text = texts.text(ShownText::own(header, preview.name()));
            let text = text.unwrap_or_else(|| name.to_string());
            let shown = format!("{text} ({})", preview.starts().len());
            maps.push(ShellMap {
                name,
                shown,
                preview,
            });
        }
        Self::sorted(maps).ok_or(ShellLoadError::NoMap)
    }

    /// `maps` in the order the setup lists them; none for no map.
    fn sorted(mut maps: Vec<ShellMap>) -> Option<Self> {
        maps.sort_by(|a, b| {
            let key = |map: &ShellMap| map.preview.starts().len();
            key(a).cmp(&key(b)).then_with(|| a.shown.cmp(&b.shown))
        });
        (!maps.is_empty()).then_some(Self(maps))
    }

    /// The map of the name `name`, none of a name the mode's shell lacks.
    pub(crate) fn named(&self, name: &MapName) -> Option<&ShellMap> {
        self.0.iter().find(|map| map.name == *name)
    }

    /// The map at `place`, one of the list's.
    pub(crate) fn at(&self, place: usize) -> &ShellMap {
        &self.0[place]
    }

    pub(crate) fn iter(&self) -> std::slice::Iter<'_, ShellMap> {
        self.0.iter()
    }
}

#[cfg(test)]
pub(crate) mod samples {
    use std::num::NonZeroU32;

    use campfire_client_files::MapPreview;
    use campfire_common::MapName;
    use campfire_values::TextId;

    use crate::shell::shell_maps::{ShellMap, ShellMaps};

    impl ShellMaps {
        /// The maps `wide`, 200 by 100, of three starts, at its west, its middle and its east
        /// edge, `bay` and `arena`, 100 by 100, of two, in an order no list takes.
        pub(crate) fn sample() -> Self {
            let map = |name: &str, width: u32, starts: &[[f32; 2]]| {
                let size = [width, 100].map(|edge| NonZeroU32::new(edge).unwrap());
                let text = TextId::new(name).unwrap();
                ShellMap {
                    name: MapName::parse(name).unwrap(),
                    shown: format!("{name} ({})", starts.len()),
                    preview: MapPreview::new(text, size, None, starts.to_vec()).unwrap(),
                }
            };
            let pair = [[0.25, 0.25], [0.75, 0.75]];
            let wide = [[0.0, 0.5], [0.5, 0.5], [1.0, 0.5]];
            Self::sorted(vec![
                map("wide", 200, &wide),
                map("bay", 100, &pair),
                map("arena", 100, &pair),
            ])
            .unwrap()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_maps_of_the_fewest_players_come_first_then_by_name() {
        let maps = ShellMaps::sample();
        let shown: Vec<&str> = maps.iter().map(|map| map.shown.as_str()).collect();
        assert_eq!(shown, ["arena (2)", "bay (2)", "wide (3)"]);
        assert_eq!(maps.at(2).name.as_str(), "wide");
        let named = |name: &str| {
            maps.named(&MapName::parse(name).unwrap())
                .map(|map| &map.shown)
        };
        assert_eq!(named("bay").map(String::as_str), Some("bay (2)"));
        assert_eq!(named("lake"), None);
        assert!(ShellMaps::sorted(Vec::new()).is_none());
    }
}
