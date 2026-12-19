use std::collections::BTreeMap;
use std::time::Duration;

use bevy::asset::{AssetServer, Handle};
use bevy::audio::{
    AudioPlayer, AudioSink, AudioSinkPlayback, AudioSource, PlaybackSettings, Volume,
};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::query::{Allow, With};
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::time::{Real, Time};
use campfire_client_files::{Music, SoundFile};
use campfire_common::{DeclaredName, PlayerSlot, Ticks};
use campfire_mode::{ChoiceData, MatchCues, MatchMusic, MatchPicks};
use campfire_sim::{MatchRate, Unpredicted};
use campfire_values::{NameId, PackagePath};
use tracing::error;

use crate::client_packages::ClientPackages;
use crate::own_player::OwnPlayer;
use crate::view::sounds::MatchSounds;
use crate::view::sounds::audio_load::AudioLoad;
use crate::view::sounds::playlist::Playlist;

/// The match's music (02-engine-core.md, Music by a choice; 03-game-scripting.md, A mode's scripts
/// may set the music): the playlists of the mode's choice, and the one of the value the player
/// holds, once known; the pieces the mode's scripts set, as the match numbers them, none for one
/// the sound file lacks; and what they last set, in place of the playlist from the first on.
#[derive(Resource, Debug)]
pub(super) struct MusicPlayer {
    music: Option<Music>,
    playlist: Option<Playlist>,
    pieces: Vec<Option<MusicPiece>>,
    set: Option<MatchMusic>,
}

/// The match's one entity, by its cues, with the music its scripts set, none before the first.
type SetMusic<'w, 's> =
    Query<'w, 's, Option<&'static MatchMusic>, (With<MatchCues>, Allow<Unpredicted>)>;

/// A piece of music the mode's scripts set: its file and its volume.
#[derive(Debug)]
struct MusicPiece {
    file: AudioLoad,
    volume: f32,
}

/// Music playing: its own volume, its rise, as it starts, and its fall, once what plays after it
/// came, which ends it.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(super) struct PlayingMusic {
    volume: f32,
    rise: MusicFade,
    fall: Option<MusicFade>,
}

/// A fade of music: how long it lasts, and how much of it passed, by the real clock, as music
/// plays on while the match stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct MusicFade {
    lasts: Duration,
    passed: Duration,
}

impl MusicPlayer {
    /// The player of the music of `file`, whose scripts set the pieces `pieces`; one the file lacks
    /// is logged, and silence when it is set.
    pub(super) fn new<'a>(
        file: &SoundFile,
        pieces: impl IntoIterator<Item = &'a DeclaredName>,
    ) -> Self {
        let pieces = pieces.into_iter().map(|name| {
            let piece = file.mode_music.get(name);
            if piece.is_none() {
                error!(
                    music = name.as_str(),
                    "a piece of music of the mode's is none of the sound file's"
                );
            }
            piece.map(|piece| MusicPiece {
                file: AudioLoad::of(piece.file.clone()),
                volume: piece.volume,
            })
        });
        Self {
            music: file.music.clone(),
            playlist: None,
            pieces: pieces.collect(),
            set: None,
        }
    }

    /// Plays the music: what the mode's scripts set, as they set it, again and again, what played
    /// falling as it rises, and on while a load puts the match's entity in place of the one before;
    /// or, before they set any, the playlist of the value the player holds of
    /// the music's choice, taken once it holds one, none for a value of no playlist, each track
    /// after the one before it ended.
    pub(super) fn play(
        (own, picks, packages): (
            OwnPlayer<'_, '_>,
            Query<'_, '_, &MatchPicks, Allow<Unpredicted>>,
            Res<'_, ClientPackages>,
        ),
        music: SetMusic<'_, '_>,
        (rate, sounds, assets): (
            Option<Res<'_, MatchRate>>,
            Res<'_, MatchSounds>,
            Res<'_, AssetServer>,
        ),
        mut player: ResMut<'_, Self>,
        mut playing: Query<'_, '_, (Entity, &mut PlayingMusic, Option<&AudioSink>)>,
        mut commands: Commands<'_, '_>,
    ) {
        let share = sounds.shares.music;
        let player = &mut *player;
        let set = music.single().map_or(player.set, Option::<&_>::copied);
        let length = |ticks: Ticks| {
            rate.as_ref()
                .map_or(Duration::ZERO, |rate| rate.lasts(ticks))
        };
        let changed = set != player.set;
        let mut rise = MusicFade::of(Duration::ZERO);
        if changed {
            player.set = set;
            let lengths = set.map(|music| [length(music.rise), length(music.fall)]);
            let [rises, falls] = lengths.unwrap_or_default();
            rise = MusicFade::of(rises);
            let fall = MusicFade::of(falls);
            for (entity, mut playing, sink) in &mut playing {
                // One that has not sounded falls at once.
                if sink.is_none() || fall.lasts.is_zero() {
                    commands.entity(entity).despawn();
                } else if playing.fall.is_none() {
                    playing.fall = Some(fall);
                }
            }
        }
        if !changed && playing.iter().any(|(_, playing, _)| playing.fall.is_none()) {
            return;
        }
        let next = if let Some(music) = set {
            (music.music)
                .and_then(|music| player.pieces[music.index()].as_mut())
                .map(|piece| (piece.file.handle(&assets).clone(), piece.volume))
        } else {
            if player.playlist.is_none() {
                let (Some(music), Ok(picks), Some(player_slot)) =
                    (player.music.as_ref(), picks.single(), own.player_slot())
                else {
                    return;
                };
                let choices = &packages.packages.data().choices;
                let Some(tracks) = held_tracks(music, choices, picks, player_slot) else {
                    return;
                };
                player.playlist = Some(Playlist::of(tracks));
            }
            let playlist = player
                .playlist
                .as_mut()
                .expect("the playlist was just taken");
            playlist.next(&assets).map(|track| (track, 1.0))
        };
        if let Some((file, volume)) = next {
            Self::start(
                &mut commands,
                file,
                PlayingMusic {
                    volume,
                    rise,
                    fall: None,
                },
                share,
            );
        }
    }

    /// Steps the fades of the music playing by the real clock, from when it first sounds, ends what
    /// fell, and sets the volume of each whose volume changed: its own, its fades' shares of it, and
    /// the music's.
    pub(super) fn mix(
        (time, sounds): (Res<'_, Time<Real>>, Res<'_, MatchSounds>),
        mut playing: Query<'_, '_, (Entity, &mut PlayingMusic, &mut AudioSink)>,
        mut commands: Commands<'_, '_>,
    ) {
        for (entity, mut playing, mut sink) in &mut playing {
            playing.rise.step(time.delta());
            if let Some(fall) = &mut playing.fall {
                fall.step(time.delta());
                if fall.share() >= 1.0 {
                    commands.entity(entity).despawn();
                    continue;
                }
            }
            let volume = playing.level(sounds.shares.music);
            if sink.volume() != volume {
                sink.set_volume(volume);
            }
        }
    }

    fn start(
        commands: &mut Commands<'_, '_>,
        file: Handle<AudioSource>,
        playing: PlayingMusic,
        share: f32,
    ) {
        commands.spawn((
            AudioPlayer(file),
            PlaybackSettings {
                volume: playing.level(share),
                ..PlaybackSettings::DESPAWN
            },
            playing,
        ));
    }
}

impl PlayingMusic {
    /// The volume it sounds at, of the music's `share`: at most 1.
    fn level(&self, share: f32) -> Volume {
        let fallen = self.fall.map_or(0.0, MusicFade::share);
        let level = self.volume * share * self.rise.share() * (1.0 - fallen);
        Volume::Linear(level.min(1.0))
    }
}

impl MusicFade {
    const fn of(lasts: Duration) -> Self {
        Self {
            lasts,
            passed: Duration::ZERO,
        }
    }

    fn step(&mut self, delta: Duration) {
        self.passed = self.passed.saturating_add(delta).min(self.lasts);
    }

    /// The share of it that passed, all of it for one of no length.
    const fn share(self) -> f32 {
        if self.lasts.is_zero() {
            1.0
        } else {
            self.passed.div_duration_f32(self.lasts)
        }
    }
}

/// The tracks of `music`'s playlist of the value the player of `player_slot` holds of its choice,
/// of the mode's `choices` and the match's `picks`, empty for a value of no playlist; none until it
/// holds one.
fn held_tracks<'m>(
    music: &'m Music,
    choices: &BTreeMap<DeclaredName, ChoiceData>,
    picks: &MatchPicks,
    player_slot: PlayerSlot,
) -> Option<&'m [PackagePath]> {
    let value = picks.value(choices, player_slot, &music.choice)?;
    Some(music.playlists.get(value).map_or(&[], Vec::as_slice))
}

#[cfg(test)]
mod tests;
