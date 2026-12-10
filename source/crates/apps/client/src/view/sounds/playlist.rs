use bevy::asset::{AssetServer, Handle};
use bevy::audio::AudioSource;
use campfire_values::PackagePath;

use crate::view::sounds::mode_audio;

/// The music's tracks in their order, each asked for at its first play and kept for the match, so
/// a track never played is never read and none is read twice (02-engine-core.md, The effects load
/// as the match starts, a track at its first play).
#[derive(Debug)]
pub(crate) struct Playlist {
    tracks: Box<[TrackLoad]>,
}

/// A track: its file, and its handle once it was asked for.
#[derive(Debug)]
struct TrackLoad {
    path: PackagePath,
    handle: Option<Handle<AudioSource>>,
}

impl Playlist {
    /// The playlist of `tracks`, none asked for.
    pub(crate) fn of(tracks: &[PackagePath]) -> Self {
        let tracks = tracks.iter().map(|path| TrackLoad {
            path: path.clone(),
            handle: None,
        });
        Self {
            tracks: tracks.collect(),
        }
    }

    /// The count of its tracks; 0 for a pick of no playlist, which plays no music.
    pub(crate) const fn len(&self) -> usize {
        self.tracks.len()
    }

    /// The handle of the track at `track`, below `len`, its load started the first time it is
    /// asked for.
    pub(crate) fn handle(&mut self, track: usize, assets: &AssetServer) -> Handle<AudioSource> {
        let TrackLoad { path, handle } = &mut self.tracks[track];
        handle
            .get_or_insert_with(|| mode_audio(assets, path))
            .clone()
    }
}

#[cfg(test)]
pub(crate) mod reach_in {
    use crate::view::sounds::playlist::Playlist;

    impl Playlist {
        /// The tracks asked for, by their places.
        pub(crate) fn asked(&self) -> Vec<usize> {
            let tracks = self.tracks.iter().enumerate();
            let asked = tracks.filter(|(_, track)| track.handle.is_some());
            asked.map(|(at, _)| at).collect()
        }
    }
}
