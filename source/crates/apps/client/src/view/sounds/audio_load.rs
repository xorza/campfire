use bevy::asset::{AssetServer, Handle};
use bevy::audio::AudioSource;
use campfire_values::PackagePath;

use crate::view::sounds::mode_audio;

/// A file of the mode's audio, and its handle once it was asked for, kept for the match, so a file
/// never asked for is never read and none is read twice (02-engine-core.md, The effects load as
/// the match starts, a speech and a track at their first play).
#[derive(Debug)]
pub(super) struct AudioLoad {
    path: PackagePath,
    handle: Option<Handle<AudioSource>>,
}

impl AudioLoad {
    /// The file at `path`, not asked for.
    pub(super) const fn of(path: PackagePath) -> Self {
        Self { path, handle: None }
    }

    /// Its handle, its load started the first time it is asked for.
    pub(super) fn handle(&mut self, assets: &AssetServer) -> &Handle<AudioSource> {
        self.handle
            .get_or_insert_with(|| mode_audio(assets, &self.path))
    }
}

#[cfg(test)]
pub(super) mod reach_in {
    use super::*;

    impl AudioLoad {
        /// The file at `path`, asked for, of `handle`.
        pub(in crate::view::sounds) const fn held(
            path: PackagePath,
            handle: Handle<AudioSource>,
        ) -> Self {
            Self {
                path,
                handle: Some(handle),
            }
        }

        /// Whether it was asked for.
        pub(in crate::view::sounds) const fn is_asked(&self) -> bool {
            self.handle.is_some()
        }
    }
}
