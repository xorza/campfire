use bevy::asset::{AssetServer, Handle};
use bevy::audio::AudioSource;
use campfire_values::PackagePath;

use crate::view::sounds::audio_load::AudioLoad;

/// The playlist's tracks in their order, each played after the one before it, from the first again
/// after the last, and the place of the next.
#[derive(Debug)]
pub(super) struct Playlist {
    tracks: Box<[AudioLoad]>,
    next: usize,
}

impl Playlist {
    /// The playlist of `tracks`, its first next.
    pub(super) fn of(tracks: &[PackagePath]) -> Self {
        Self {
            tracks: tracks.iter().cloned().map(AudioLoad::of).collect(),
            next: 0,
        }
    }

    /// The handle of its next track, which the one after it follows; none of no track, as a pick of
    /// no playlist gives, which plays no music.
    pub(super) fn next(&mut self, assets: &AssetServer) -> Option<Handle<AudioSource>> {
        let handle = self.tracks.get_mut(self.next)?.handle(assets).clone();
        self.next = (self.next + 1) % self.tracks.len();
        Some(handle)
    }
}

#[cfg(test)]
mod tests;
