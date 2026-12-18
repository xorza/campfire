use std::sync::Arc;

use bevy::asset::{Assets, Handle};
use bevy::audio::AudioSource;
use campfire_client_files::SoundEvent;
use campfire_values::PackagePath;

/// A sound's files, its attack's and its decay's, by their handles, and their sources once each
/// loaded.
#[derive(Debug)]
pub(super) struct EventFiles {
    files: Box<[Handle<AudioSource>]>,
    attack: Box<[Handle<AudioSource>]>,
    decay: Box<[Handle<AudioSource>]>,
    loaded: Option<Arc<EventSources>>,
}

/// A sound's files, its attack's and its decay's, each loaded, which its plays decode.
#[derive(Debug)]
pub(super) struct EventSources {
    pub(super) files: Box<[AudioSource]>,
    pub(super) attack: Box<[AudioSource]>,
    pub(super) decay: Box<[AudioSource]>,
}

impl EventFiles {
    /// The files of `event`, each handle as `load` gives it.
    pub(super) fn of(
        event: &SoundEvent,
        mut load: impl FnMut(&PackagePath) -> Handle<AudioSource>,
    ) -> Self {
        let mut handles = |paths: &[PackagePath]| paths.iter().map(&mut load).collect();
        Self {
            files: handles(&event.files),
            attack: handles(&event.attack),
            decay: handles(&event.decay),
            loaded: None,
        }
    }

    /// Its sources, of `sources`, taken once each of its files loaded; none before.
    pub(super) fn sources(&mut self, sources: &Assets<AudioSource>) -> Option<Arc<EventSources>> {
        if self.loaded.is_none() {
            let take = |handles: &[Handle<AudioSource>]| {
                let taken = handles.iter().map(|handle| sources.get(handle).cloned());
                taken.collect::<Option<Box<[_]>>>()
            };
            self.loaded = Some(Arc::new(EventSources {
                files: take(&self.files)?,
                attack: take(&self.attack)?,
                decay: take(&self.decay)?,
            }));
        }
        self.loaded.clone()
    }
}
