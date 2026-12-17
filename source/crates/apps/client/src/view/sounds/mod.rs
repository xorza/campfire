use std::collections::BTreeMap;
use std::num::NonZeroUsize;

use bevy::app::{App, Plugin, PostStartup, Update};
use bevy::asset::{AssetPath, AssetServer, Handle};
use bevy::audio::{
    AudioPlayer, AudioSinkPlayback, AudioSource, PlaybackSettings, SpatialAudioSink,
    SpatialListener, Volume,
};
use bevy::camera::Camera3d;
use bevy::ecs::change_detection::{DetectChanges, Ref};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::message::MessageReader;
use bevy::ecs::query::{Added, Allow, Has, With, Without};
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::schedule::common_conditions::resource_exists;
use bevy::ecs::system::{Commands, Local, Query, Res, ResMut, Single};
use bevy::math::Vec3;
use bevy::transform::components::{GlobalTransform, Transform};
use campfire_client_files::{
    Hearers, Listener, Music, SoundFile, SoundLimit, SoundPick, SoundRange, SoundVolumes, ZoomBoost,
};
use campfire_common::{DeclaredName, PlayerSlot};
use campfire_mode::{ChoiceData, MatchPicks};
use campfire_production::MadeAt;
use campfire_sim::{EntityIndex, Unpredicted};
use campfire_units::{Leaving, Owner, TypeOriginBook};
use campfire_values::{NameId, PackageIndex, PackagePath, Relation, Team, UnitType};
use tracing::error;

use crate::client_packages::ClientPackages;
use crate::own_player::OwnPlayer;
use crate::player_settings;
use crate::selection::{Selection, SelectionSystems, SelectionVoice};
use crate::view::client_data::ClientLoad;
use crate::view::effects::effect_book::{EffectBook, SoundId};
use crate::view::effects::particle_run::{HeardAt, ParticleRun, SoundSource};
use crate::view::ground_heights::GroundHeights;
use crate::view::level_rise::LevelRise;
use crate::view::package_source::PackageAssets;
use crate::view::sounds::playlist::Playlist;
use crate::view::view_dice::ViewDice;
use crate::view::view_systems::ViewSystems;

mod playlist;

/// The match's sounds (02-engine-core.md, The client plays by Bevy's audio; 02-engine-core.md, A
/// sound falls off as the release game's and fades to its range's end; 02-engine-core.md, The
/// listener is the game's microphone; 02-engine-core.md, A look names its voices;
/// 02-engine-core.md, Music by a choice): each sound an effect, a fire or a voice plays starts once
/// the frame's effects ran, if its player hears it and its limit leaves room, of a file its pick
/// draws, at a volume and a pitch drawn of its ranges; a positional one sounds from its place, its
/// volume following the listener each frame by its fade and the zoom; a flat one sounds at its
/// volume; and the music plays the playlist of the player's pick, one track after another, from its
/// first again after its last.
#[derive(Debug)]
pub(crate) struct SoundsPlugin;

/// The match's sounds: each sound's files, by the sound's id, the turn of each sound of files in
/// turn and the last file each drew, the mode's sound file, each type's voices, the sound of a
/// unit's rise, the playlist of the player's pick, once known, and its next track, the plays
/// started, which order them by age, and the dice of the draws.
#[derive(Resource, Debug)]
struct MatchSounds {
    files: Vec<Box<[Handle<AudioSource>]>>,
    picks: Vec<FilePick>,
    mix: SoundFile,
    voices: Vec<TypeVoices>,
    promoted: Option<SoundId>,
    playlist: Option<Playlist>,
    track: usize,
    started: u64,
    dice: ViewDice,
}

/// The file a sound's play draws next: the last drawn, none before the first.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct FilePick {
    last: Option<usize>,
}

/// A type's voices, each by its sound's id.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct TypeVoices {
    select: Option<SoundId>,
    walk: Option<SoundId>,
    attack: Option<SoundId>,
    created: Option<SoundId>,
}

/// A sound playing: its id, its place, none for a flat one, the volume its draw gave, and the
/// count of plays before it, its age.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
struct PlayingSound {
    sound: SoundId,
    at: Option<Vec3>,
    volume: f32,
    started: u64,
}

/// A play alive this frame, of the plays before it and those it started: its entity, its sound
/// and its age.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct LivePlay {
    entity: Entity,
    sound: SoundId,
    started: u64,
}

/// What a sound's limit leaves a new play of it: room, none, or the place of the oldest play it
/// stops.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Room {
    Free,
    Full,
    Oldest(usize),
}

/// The units new to the client: each one's type, place, player and team, whether it leaves its
/// producer, and whether a producer made it at a place, which say a producer made it.
type TrainedUnits<'w, 's> = Query<
    'w,
    's,
    (
        &'static UnitType,
        &'static GlobalTransform,
        &'static Owner,
        &'static Team,
        Option<&'static Leaving>,
        Has<MadeAt>,
    ),
    (Added<UnitType>, Allow<Unpredicted>),
>;

/// A track of the music playing.
#[derive(Component, Debug)]
struct MusicTrack;

/// The listener's ears, which stand at the microphone and turn with the camera.
#[derive(Component, Debug)]
struct Ears;

/// Where the listener hears from this frame, and the share of the positional volume the zoom
/// gives.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
struct Hearing {
    at: Vec3,
    zoom: f32,
}

/// How the listener hears a positional play this frame: the share of its volume its distance and
/// the zoom leave it, and where its emitter stands, in its direction from the listener.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Heard {
    share: f32,
    emitter: Vec3,
}

/// The gap between the listener's ears, and the distance from it each positional play sounds
/// from, in meters: near enough that rodio's fall-off by the inverse square, `min(1, 1 / d²)`,
/// holds each ear at its whole, so the play's own fade alone sets its volume, and the gap a
/// third of it, so the direction pans it.
const EAR_GAP: f32 = 0.2;
const EMITTER: f32 = 0.5;

impl Plugin for SoundsPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Hearing {
            at: Vec3::ZERO,
            zoom: 1.0,
        });
        app.add_systems(PostStartup, Self::load.before(ClientLoad::drop));
        app.add_systems(
            Update,
            (
                Self::listen,
                // A mode of no effects holds no sound of theirs: its looks name none, and it plays
                // its music alone.
                (
                    (Self::voice, Self::play, Self::mix)
                        .chain()
                        .run_if(resource_exists::<EffectBook>),
                    Self::music,
                )
                    .chain()
                    .run_if(resource_exists::<MatchSounds>),
            )
                .chain()
                .after(ViewSystems)
                .after(SelectionSystems),
        );
    }
}

impl SoundsPlugin {
    /// Loads each sound's files and each type's voices, of the effects the effects' load read,
    /// none in a mode of no effects, which still plays its music; logs a choice or a value of the
    /// music the mode lacks, which plays no music.
    fn load(
        (load, packages): (Res<'_, ClientLoad>, Res<'_, ClientPackages>),
        book: Option<Res<'_, EffectBook>>,
        origins: Res<'_, TypeOriginBook>,
        assets: Res<'_, AssetServer>,
        mut commands: Commands<'_, '_>,
    ) {
        let book = book.as_deref();
        let path = |path| mode_audio(&assets, path);
        let sounds = book.map_or(&[][..], EffectBook::sounds);
        let files = sounds
            .iter()
            .map(|sound| sound.files.iter().map(path).collect())
            .collect();
        let voices = origins
            .iter()
            .map(|(_, origin)| {
                let look = load.of(origin.package).units.units().get(&*origin.name);
                let voices = look.map(|look| &look.voices);
                let id = |name: Option<&DeclaredName>| {
                    let name = name?;
                    let id = book.and_then(|book| book.sound_id(name));
                    if id.is_none() {
                        let (look, voice) = (&*origin.name, name.as_str());
                        error!(
                            look,
                            voice, "a look's voice names no sound of the effects file"
                        );
                    }
                    id
                };
                voices.map_or_else(TypeVoices::default, |voices| TypeVoices {
                    select: id(voices.select.as_ref()),
                    walk: id(voices.walk.as_ref()),
                    attack: id(voices.attack.as_ref()),
                    created: id(voices.created.as_ref()),
                })
            })
            .collect();
        if let Some(music) = &load.sound.music {
            let choice = music.choice.as_str();
            match packages.packages.data().choices.get(&music.choice) {
                None => error!(choice, "the music names no choice of the mode"),
                Some(data) => {
                    let unknown = music
                        .playlists
                        .keys()
                        .filter(|value| !data.values.contains(value));
                    for value in unknown {
                        let value = value.as_str();
                        error!(choice, value, "the music names no value of its choice");
                    }
                }
            }
        }
        let promoted = load.sound.promoted.as_ref().and_then(|name| {
            let id = book.and_then(|book| book.sound_id(name));
            if id.is_none() {
                error!(
                    sound = name.as_str(),
                    "the sound of a rise is none of the effects file's"
                );
            }
            id
        });
        commands.spawn((Ears, SpatialListener::new(EAR_GAP), Transform::default()));
        commands.insert_resource(MatchSounds {
            files,
            picks: vec![FilePick::default(); sounds.len()],
            mix: SoundFile {
                volumes: player_settings::volumes(&load.settings, load.sound.volumes),
                ..load.sound.clone()
            },
            voices,
            promoted,
            playlist: None,
            track: 0,
            started: 0,
            dice: ViewDice::new(0x5eed_50da),
        });
    }

    /// Stands the listener at the microphone of the camera, facing as it faces, and takes the
    /// zoom's share of the positional volume: as the camera moved, and as the ground or the
    /// sounds' mix came, each of which the microphone's place is of; a camera that stands casts
    /// no ray.
    fn listen(
        camera: Single<'_, '_, Ref<'_, GlobalTransform>, (With<Camera3d>, Without<Ears>)>,
        heights: Option<Res<'_, GroundHeights>>,
        sounds: Option<Res<'_, MatchSounds>>,
        mut ears: Query<'_, '_, &mut Transform, With<Ears>>,
        mut hearing: ResMut<'_, Hearing>,
    ) {
        let ground_came = heights.as_ref().is_some_and(DetectChanges::is_changed);
        let mix_came = sounds.as_ref().is_some_and(DetectChanges::is_added);
        if !(camera.is_changed() || ground_came || mix_came) {
            return;
        }
        let (_, turn, camera) = camera.to_scale_rotation_translation();
        let forward = turn * Vec3::NEG_Z;
        let ground = match heights.as_deref() {
            Some(heights) => heights.hit(camera, forward),
            None => ground_plane(camera, forward),
        };
        let mix = sounds.as_deref().map(|sounds| &sounds.mix);
        let listener = mix.and_then(|mix| mix.listener);
        let at = ground.map_or(camera, |ground| microphone(ground, camera, listener));
        let zoom = mix
            .and_then(|mix| mix.zoom)
            .map_or(1.0, |zoom| zoom_volume(camera.distance(at), zoom));
        *hearing = Hearing { at, zoom };
        for mut transform in &mut ears {
            *transform = Transform::from_translation(at).with_rotation(turn);
        }
    }

    /// Asks each voice of the frame: each voice the player's pick and orders ask of the
    /// selection, of its first unit of one, the created voice of each unit of the player's
    /// that a producer made, and the sound of each unit's rise, at the unit, its owner's
    /// (02-engine-core.md, A level's rise shows over its unit).
    fn voice(
        own: OwnPlayer<'_, '_>,
        (selection, index): (Res<'_, Selection>, Res<'_, EntityIndex>),
        units: Query<'_, '_, (&UnitType, &GlobalTransform, &Team), Allow<Unpredicted>>,
        (made, owners): (
            TrainedUnits<'_, '_>,
            Query<'_, '_, (&Owner, &Team), Allow<Unpredicted>>,
        ),
        (mut asked, mut rises): (
            MessageReader<'_, '_, SelectionVoice>,
            MessageReader<'_, '_, LevelRise>,
        ),
        mut run: ResMut<'_, ParticleRun>,
        sounds: Res<'_, MatchSounds>,
    ) {
        let own_slot = own.player_slot();
        let mut ask = |voice: SelectionVoice| {
            let first = selection.get().iter().find_map(|&unit| {
                let (unit_type, place, &team) = units.get(index.get(unit)?).ok()?;
                let voices = sounds.voices.get(unit_type.index())?;
                let sound = voices.of(voice)?;
                Some((sound, place.translation(), team))
            });
            if let Some((sound, at, team)) = first {
                run.hear(HeardAt {
                    sound,
                    at,
                    source: Some(SoundSource {
                        owner: own_slot,
                        team,
                    }),
                });
            }
        };
        for &voice in asked.read() {
            ask(voice);
        }
        for (unit_type, place, owner, &team, leaving, made_at) in &made {
            let trained = leaving.is_some_and(|leaving| leaving.walks_out()) || made_at;
            if !trained || Some(owner.player_slot()) != own_slot {
                continue;
            }
            let voices = sounds.voices.get(unit_type.index());
            if let Some(sound) = voices.and_then(|voices| voices.created) {
                run.hear(HeardAt {
                    sound,
                    at: place.translation(),
                    source: Some(SoundSource {
                        owner: own_slot,
                        team,
                    }),
                });
            }
        }
        for rise in rises.read() {
            let (Some(sound), Ok((owner, &team))) = (sounds.promoted, owners.get(rise.unit)) else {
                continue;
            };
            run.hear(HeardAt {
                sound,
                at: rise.at,
                source: Some(SoundSource {
                    owner: Some(owner.player_slot()),
                    team,
                }),
            });
        }
    }

    /// Starts each sound the frame's effects, fires and voices played that the player hears and
    /// its limit leaves room for among the plays alive and those the frame started, the oldest of
    /// an interrupting sound stopped in its place.
    fn play(
        own: OwnPlayer<'_, '_>,
        (book, mut run): (Res<'_, EffectBook>, ResMut<'_, ParticleRun>),
        mut sounds: ResMut<'_, MatchSounds>,
        playing: Query<'_, '_, (Entity, &PlayingSound)>,
        mut commands: Commands<'_, '_>,
        mut live: Local<'_, Vec<LivePlay>>,
    ) {
        if run.is_silent() {
            return;
        }
        live.clear();
        live.extend(playing.iter().map(|(entity, play)| LivePlay {
            entity,
            sound: play.sound,
            started: play.started,
        }));
        let relation = |team| own.relation_to(team);
        for heard in run.take_heard() {
            let event = book.sound(heard.sound);
            if !hears(event.heard_by, heard.source, own.player_slot(), relation) {
                continue;
            }
            // A sound of no file plays nothing, and takes no play's room.
            let Some(count) = NonZeroUsize::new(sounds.files[heard.sound.index()].len()) else {
                continue;
            };
            let same = live
                .iter()
                .enumerate()
                .filter(|(_, play)| play.sound == heard.sound)
                .map(|(at, play)| (at, play.started));
            match room(event.limit, same) {
                Room::Free => {}
                Room::Full => continue,
                Room::Oldest(at) => {
                    commands.entity(live.swap_remove(at).entity).despawn();
                }
            }
            let sounds = &mut *sounds;
            let files = &sounds.files[heard.sound.index()];
            let pick = &mut sounds.picks[heard.sound.index()];
            let drawn = sounds.dice.below(count);
            let at = pick.next(event.pick, count.get(), drawn);
            let loss = sounds.dice.share();
            let volume = event.volume * (1.0 - event.loss * loss);
            let rate = sounds.dice.share();
            let [low, high] = event.pitch;
            let speed = low + (high - low) * rate;
            sounds.started += 1;
            let play = PlayingSound {
                sound: heard.sound,
                at: event.range.map(|_| heard.at),
                volume,
                started: sounds.started,
            };
            let entity = commands.spawn((
                AudioPlayer(files[at].clone()),
                PlaybackSettings {
                    volume: start_volume(volume, play.at, sounds.mix.volumes),
                    speed,
                    spatial: play.at.is_some(),
                    ..PlaybackSettings::DESPAWN
                },
                Transform::default(),
                play,
            ));
            live.push(LivePlay {
                entity: entity.id(),
                sound: heard.sound,
                started: sounds.started,
            });
        }
    }

    /// Sets each positional play's volume by its draw, its class, its fade from the listener and
    /// the zoom, and stands its emitter in its direction from the listener; a flat play keeps
    /// the volume it started at (`start_volume`).
    fn mix(
        (book, sounds, hearing): (Res<'_, EffectBook>, Res<'_, MatchSounds>, Res<'_, Hearing>),
        mut positional: Query<'_, '_, (&PlayingSound, &mut SpatialAudioSink, &mut Transform)>,
    ) {
        let volumes = sounds.mix.volumes;
        for (play, mut sink, mut transform) in &mut positional {
            let (Some(at), Some(range)) = (play.at, book.sound(play.sound).range) else {
                continue;
            };
            let heard = Heard::of(at, range, *hearing);
            let volume = play.volume * volumes.positional * heard.share;
            sink.set_volume(Volume::Linear(volume));
            transform.translation = heard.emitter;
        }
    }

    /// Plays the music: the playlist of the value the player holds of the music's choice, taken once
    /// it holds one, none for a value of no playlist; each track after the last
    /// ends, from its first again after its last.
    fn music(
        (own, picks, packages): (
            OwnPlayer<'_, '_>,
            Query<'_, '_, &MatchPicks, Allow<Unpredicted>>,
            Res<'_, ClientPackages>,
        ),
        mut sounds: ResMut<'_, MatchSounds>,
        playing: Query<'_, '_, (), With<MusicTrack>>,
        assets: Res<'_, AssetServer>,
        mut commands: Commands<'_, '_>,
    ) {
        if sounds.playlist.is_none() {
            let (Some(music), Ok(picks), Some(player_slot)) =
                (sounds.mix.music.as_ref(), picks.single(), own.player_slot())
            else {
                return;
            };
            let choices = &packages.packages.data().choices;
            let Some(tracks) = held_tracks(music, choices, picks, player_slot) else {
                return;
            };
            sounds.playlist = Some(Playlist::of(tracks));
        }
        if !playing.is_empty() {
            return;
        }
        let sounds = &mut *sounds;
        let Some(playlist) = sounds.playlist.as_mut() else {
            return;
        };
        if playlist.len() == 0 {
            return;
        }
        let track = playlist.handle(sounds.track % playlist.len(), &assets);
        sounds.track = (sounds.track + 1) % playlist.len();
        commands.spawn((
            AudioPlayer(track),
            PlaybackSettings {
                volume: Volume::Linear(sounds.mix.volumes.music),
                ..PlaybackSettings::DESPAWN
            },
            MusicTrack,
        ));
    }
}

impl Heard {
    /// How the listener of `hearing` hears a sound at `at` of the range `range`: its fade by its
    /// distance times the zoom's share, from the direction of its place.
    fn of(at: Vec3, range: SoundRange, hearing: Hearing) -> Self {
        let away = at - hearing.at;
        Self {
            share: hearing.zoom * fade(away.length(), range.full, range.silent),
            emitter: hearing.at + away.normalize_or_zero() * EMITTER,
        }
    }
}

impl TypeVoices {
    /// Its sound of `voice`.
    const fn of(self, voice: SelectionVoice) -> Option<SoundId> {
        match voice {
            SelectionVoice::Select => self.select,
            SelectionVoice::Move => self.walk,
            SelectionVoice::Attack => self.attack,
        }
    }
}

impl FilePick {
    /// The file of `count` a play draws, `drawn` a place below `count` at random: of a random
    /// pick, the drawn one, the next one in place of the last drawn of a list of more than two, as
    /// `AudioEventRTS::generateFilename` draws it; of a pick in turn, the one after the last.
    fn next(&mut self, pick: SoundPick, count: usize, drawn: usize) -> usize {
        debug_assert!(drawn < count, "a place among the files");
        let at = match (pick, self.last) {
            (SoundPick::InTurn, Some(last)) => (last + 1) % count,
            (SoundPick::InTurn, None) => 0,
            (SoundPick::Random, last) if last == Some(drawn) && count > 2 => (drawn + 1) % count,
            (SoundPick::Random, _) => drawn,
        };
        self.last = Some(at);
        at
    }
}

/// The handle of the mode package's audio file at `path`, its load started.
fn mode_audio(assets: &AssetServer, path: &PackagePath) -> Handle<AudioSource> {
    assets.load(AssetPath::from(PackageAssets::asset_path(
        PackageIndex::MODE,
        path,
    )))
}

/// The room `limit` leaves a new play of a sound, `same` the place and the age of each play of it
/// alive, as `MilesAudioManager::doesViolateLimit` counts them: full at `limit`'s count, its
/// oldest stopped when it interrupts; free of no limit.
fn room(limit: Option<SoundLimit>, same: impl Iterator<Item = (usize, u64)> + Clone) -> Room {
    let Some(limit) = limit else {
        return Room::Free;
    };
    if same.clone().count() < usize::from(limit.count.get()) {
        Room::Free
    } else if limit.interrupt {
        let (oldest, _) = same
            .min_by_key(|&(_, started)| started)
            .expect("a full limit counts a play");
        Room::Oldest(oldest)
    } else {
        Room::Full
    }
}

/// Whether the player of `own` hears a sound `heard_by` its source `source`, by the player's
/// relation to a team as `relation` gives it: a sound of no source every player hears.
fn hears(
    heard_by: Hearers,
    source: Option<SoundSource>,
    own: Option<PlayerSlot>,
    relation: impl Fn(Team) -> Option<Relation>,
) -> bool {
    let Some(source) = source else {
        return true;
    };
    let mine = own.is_some() && source.owner == own;
    match heard_by {
        Hearers::Everyone => true,
        Hearers::Owner => mine,
        Hearers::Allies => !mine && relation(source.team) == Some(Relation::Friendly),
        Hearers::Enemies => relation(source.team) == Some(Relation::Hostile),
    }
}

/// The volume a play of the draw `volume` starts at: a flat one's own, its draw times its class's
/// of `volumes`, which nothing changes while it plays; one at the place `at` none, until the mix
/// hears it from the listener.
fn start_volume(volume: f32, at: Option<Vec3>, volumes: SoundVolumes) -> Volume {
    match at {
        Some(_) => Volume::Linear(0.0),
        None => Volume::Linear(volume * volumes.flat),
    }
}

/// The share of a positional sound's volume at `distance` from the listener: all of it up to
/// `full`; past it `full / distance`, as the release game falls off, times `1 − ((distance − full)
/// / (silent − full))⁴`, TheSuperHackers' fade in place of its cut; and none from `silent`
/// (02-engine-core.md, A sound falls off as the release game's and fades to its range's end).
fn fade(distance: f32, full: f32, silent: f32) -> f32 {
    if distance >= silent {
        0.0
    } else if distance <= full {
        1.0
    } else {
        full / distance * (1.0 - ((distance - full) / (silent - full)).powi(4))
    }
}

/// The microphone between `ground`, the camera's point on the ground, and `camera`: toward the
/// camera, `listener`'s height above the ground or its share of the way, whichever is nearer,
/// as `AudioManager::update` places it; the camera's own place for a mode of no listener.
fn microphone(ground: Vec3, camera: Vec3, listener: Option<Listener>) -> Vec3 {
    let Some(listener) = listener else {
        return camera;
    };
    let up = camera - ground;
    let share = if up.y <= listener.height || up.y <= 0.0 {
        listener.share
    } else {
        (listener.height / up.y).min(listener.share)
    };
    ground + up * share
}

/// The share of the positional volume a camera `distance` from the microphone gives: all of it
/// within `near`, `1 − boost` from `far`, and between them, the boost falling linearly.
fn zoom_volume(distance: f32, zoom: ZoomBoost) -> f32 {
    if distance < zoom.near {
        1.0
    } else if distance < zoom.far {
        1.0 - (distance - zoom.near) / (zoom.far - zoom.near) * zoom.boost
    } else {
        1.0 - zoom.boost
    }
}

/// Where a ray from `origin` along `direction` meets the plane at height 0; none for one that
/// does not.
fn ground_plane(origin: Vec3, direction: Vec3) -> Option<Vec3> {
    if direction.y >= 0.0 {
        return None;
    }
    Some(origin + direction * (-origin.y / direction.y))
}

/// The tracks of `music`'s playlist of the value the player of `player_slot` holds of its choice, of
/// the mode's `choices` and the match's `picks`, empty for a value of no playlist; none until it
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
