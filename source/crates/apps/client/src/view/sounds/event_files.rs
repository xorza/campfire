use std::sync::Arc;

use bevy::asset::{AssetServer, Assets};
use bevy::audio::AudioSource;
use campfire_client_files::SoundEvent;
use campfire_values::PackagePath;

use crate::view::sounds::audio_load::AudioLoad;

/// A sound's files, its attack's and its decay's, and their sources once each loaded.
#[derive(Debug)]
pub(super) struct EventFiles {
    files: Box<[AudioLoad]>,
    attack: Box<[AudioLoad]>,
    decay: Box<[AudioLoad]>,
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
    /// The files of `event`, each as `load` gives it.
    pub(super) fn of(event: &SoundEvent, mut load: impl FnMut(&PackagePath) -> AudioLoad) -> Self {
        let mut loads = |paths: &[PackagePath]| paths.iter().map(&mut load).collect();
        Self {
            files: loads(&event.files),
            attack: loads(&event.attack),
            decay: loads(&event.decay),
            loaded: None,
        }
    }

    /// Asks for each of its files not asked for.
    pub(super) fn ask(&mut self, assets: &AssetServer) {
        for load in self.each() {
            load.handle(assets);
        }
    }

    /// Its sources, of `sources`, taken once each of its files loaded, each asked for the first
    /// time; none before.
    pub(super) fn sources(
        &mut self,
        assets: &AssetServer,
        sources: &Assets<AudioSource>,
    ) -> Option<Arc<EventSources>> {
        if self.loaded.is_none() {
            self.ask(assets);
            let take = |loads: &mut [AudioLoad]| {
                let taken = loads
                    .iter_mut()
                    .map(|load| sources.get(load.handle(assets)).cloned());
                taken.collect::<Option<Box<[_]>>>()
            };
            self.loaded = Some(Arc::new(EventSources {
                files: take(&mut self.files)?,
                attack: take(&mut self.attack)?,
                decay: take(&mut self.decay)?,
            }));
        }
        self.loaded.clone()
    }

    /// Whether a file of it loads still, each asked for the first time: none of one a file of
    /// which failed, which never loads.
    pub(super) fn is_loading(
        &mut self,
        assets: &AssetServer,
        sources: &Assets<AudioSource>,
    ) -> bool {
        self.sources(assets, sources).is_none()
            && !(self.each()).any(|load| assets.load_state(load.handle(assets)).is_failed())
    }

    fn each(&mut self) -> impl Iterator<Item = &mut AudioLoad> {
        (self.files.iter_mut())
            .chain(&mut self.attack)
            .chain(&mut self.decay)
    }
}
