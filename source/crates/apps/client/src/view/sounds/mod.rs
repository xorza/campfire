use std::collections::BTreeMap;
use std::num::NonZeroUsize;

use bevy::app::{App, Plugin, PostStartup, Update};
use bevy::asset::{AssetPath, AssetServer, Assets, Handle};
use bevy::audio::{
    AddAudioSource, AudioPlayer, AudioSinkPlayback, AudioSource, PlaybackSettings,
    SpatialAudioSink, SpatialListener, Volume,
};
use bevy::camera::{Camera, Camera3d};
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
use bevy::time::Time;
use bevy::transform::components::{GlobalTransform, Transform};
use campfire_client_files::{
    Hearers, Listener, Music, SoundFile, SoundLimit, SoundLoops, SoundRange, SoundSight,
    SoundVolumes, ZoomBoost,
};
use campfire_common::{DeclaredName, PlayerSlot};
use campfire_mode::{ChoiceData, MatchPicks};
use campfire_production::MadeAt;
use campfire_sim::{EntityIndex, Unpredicted};
use campfire_units::{Leaving, Owner, TypeOriginBook};
use campfire_values::{NameId, PackageIndex, PackagePath, Relation, Team, UnitType};
use campfire_vision::{CellBits, SeenCells};
use tracing::error;

use crate::client_packages::ClientPackages;
use crate::own_player::OwnPlayer;
use crate::player_settings;
use crate::selection::{Selection, SelectionSystems, SelectionVoice};
use crate::view::client_data::ClientLoad;
use crate::view::effects::effect_book::{EffectBook, SoundId};
use crate::view::effects::particle_run::{HeardAt, ParticleRun, SoundSource};
use crate::view::fog::MatchFog;
use crate::view::ground_heights::GroundHeights;
use crate::view::level_rise::LevelRise;
use crate::view::package_source::PackageAssets;
use crate::view::sounds::event_files::EventFiles;
use crate::view::sounds::file_pick::FilePick;
use crate::view::sounds::held_plays::{HeldPlay, HeldPlays};
use crate::view::sounds::play_portions::{PlayDraw, PlayPortions};
use crate::view::sounds::playlist::Playlist;
use crate::view::sounds::sound_play::{PlayStop, SoundPlay};
use crate::view::view_dice::ViewDice;
use crate::view::view_systems::ViewSystems;

mod event_files;
mod file_pick;
mod held_plays;
mod play_portions;
mod playlist;
mod sound_play;

/// The match's sounds (02-engine-core.md, The client plays by Bevy's audio; 02-engine-core.md, A
/// sound falls off as the release game's and fades to its range's end; 02-engine-core.md, The
/// listener is the game's microphone; 02-engine-core.md, A look names its voices;
/// 02-engine-core.md, Music by a choice; eva-and-sound.md, A play is its portions;
/// eva-and-sound.md, A loop is held): each sound an effect, a fire or a voice plays, or a holder
/// holds, starts once the frame's effects ran, if its player hears it, its files loaded and its
/// limit leaves room, its first file as its pick draws it, at a volume and a pitch drawn of its
/// ranges, and plays its portions; a held one follows its holder, stops past its time and is cut as
/// its holder goes; a positional one sounds from its place, its volume following the listener each
/// frame by its fade and the zoom; a flat one sounds at its volume; and the music plays the
/// playlist of the player's pick, one track after another, from its first again after its last.
#[derive(Debug)]
pub(crate) struct SoundsPlugin;

/// The match's sounds: each sound's files, by the sound's id, the turn of each sound of files in
/// turn and the first file each play of it drew last, the mode's sound file, each type's voices,
/// the sound of a unit's rise, the playlist of the player's pick, once known, and its next track,
/// the plays started, which order them by age, and the dice of the draws.
#[derive(Resource, Debug)]
struct MatchSounds {
    files: Vec<EventFiles>,
    picks: Vec<FilePick>,
    mix: SoundFile,
    voices: Vec<TypeVoices>,
    promoted: Option<SoundId>,
    playlist: Option<Playlist>,
    track: usize,
    started: u64,
    dice: ViewDice,
}

/// A type's voices, each by its sound's id.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct TypeVoices {
    select: Option<SoundId>,
    walk: Option<SoundId>,
    attack: Option<SoundId>,
    created: Option<SoundId>,
}

/// A sound playing: its id, its place, none for a flat one, the entity whose place it follows,
/// none for none, the volume its draw gave, and the count of plays before it, its age.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
struct PlayingSound {
    sound: SoundId,
    at: Option<Vec3>,
    follows: Option<Entity>,
    volume: f32,
    started: u64,
}

/// A play asked: its sound, its place, the entity that holds it, none for a play no holder holds,
/// and the unit it plays for.
#[derive(Debug, Clone, Copy, PartialEq)]
struct PlayAsk {
    sound: SoundId,
    at: Vec3,
    holder: Option<Entity>,
    source: Option<SoundSource>,
}

/// What the player sees as a play starts: the fog's grid, none in a mode of no vision, and the
/// cells its team sees, none for a spectator, who sees every cell.
#[derive(Debug, Clone, Copy)]
struct Sight<'a> {
    fog: Option<&'a MatchFog>,
    seen: Option<&'a CellBits>,
}

/// A play started: its entity and its stop.
#[derive(Debug, Clone)]
struct StartedPlay {
    entity: Entity,
    stop: PlayStop,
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

/// The cameras of the world's view, the one a play off the screen is muffled by.
type ViewCameras<'w, 's> =
    Query<'w, 's, (&'static Camera, &'static GlobalTransform), With<Camera3d>>;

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
        app.add_audio_source::<SoundPlay>();
        app.init_resource::<HeldPlays>();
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
                    (Self::voice, Self::play, Self::release, Self::mix)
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
        let path = |path: &PackagePath| mode_audio(&assets, path);
        let sounds = book.map_or(&[][..], EffectBook::sounds);
        let files = sounds
            .iter()
            .map(|sound| EventFiles::of(sound, path))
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

    /// Starts each sound the frame's effects, fires and voices played, and each a holder holds that
    /// plays for it no more, that the player hears, its files loaded, and its limit leaves room
    /// for among the plays alive and those the frame started, the oldest of an interrupting sound
    /// stopped in its place; a play its holder holds still it holds to the later time.
    fn play(
        (own, fog): (OwnPlayer<'_, '_>, Option<Res<'_, MatchFog>>),
        (book, mut run): (Res<'_, EffectBook>, ResMut<'_, ParticleRun>),
        (mut sounds, mut held): (ResMut<'_, MatchSounds>, ResMut<'_, HeldPlays>),
        (sources, mut plays): (Res<'_, Assets<AudioSource>>, ResMut<'_, Assets<SoundPlay>>),
        (playing, places, cameras): (
            Query<'_, '_, (Entity, &PlayingSound)>,
            Query<'_, '_, &GlobalTransform>,
            ViewCameras<'_, '_>,
        ),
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
        let seen = own.seen_cells();
        let sight = Sight {
            fog: fog.as_deref(),
            seen: seen.as_deref().map(SeenCells::cells),
        };
        let camera = cameras.single().ok();
        let mut start = |ask: PlayAsk| {
            let event = book.sound(ask.sound);
            if !hears(event.heard_by, ask.source, own.player_slot(), relation) {
                return None;
            }
            let at = event.range.map(|_| ask.at);
            if event.heard_in == SoundSight::Seen && at.is_some_and(|at| !sight.sees(at)) {
                return None;
            }
            // A sound whose files have not loaded is not heard: late, it would be wrong.
            let event_sources = sounds.files[ask.sound.index()].sources(&sources)?;
            let count = NonZeroUsize::new(event_sources.files.len()).expect("a sound of a file");
            let same = live
                .iter()
                .enumerate()
                .filter(|(_, play)| play.sound == ask.sound)
                .map(|(at, play)| (at, play.started));
            match room(event.limit, same) {
                Room::Free => {}
                Room::Full => return None,
                Room::Oldest(at) => {
                    commands.entity(live.swap_remove(at).entity).despawn();
                }
            }
            let sounds = &mut *sounds;
            let drawn = sounds.dice.below(count);
            let first = sounds.picks[ask.sound.index()].next(event.pick, count.get(), drawn);
            let loss = sounds.dice.share();
            let volume = event.volume * (1.0 - event.loss * loss);
            let rate = sounds.dice.share();
            let [low, high] = event.pitch;
            let speed = low + (high - low) * rate;
            sounds.started += 1;
            let loops = match (event.loops, ask.holder) {
                (SoundLoops::Held, None) => SoundLoops::ONCE,
                (loops, _) => loops,
            };
            let draw = PlayDraw {
                first,
                loops,
                dice: ViewDice::new(sounds.started),
            };
            let stop = PlayStop::default();
            let portions = PlayPortions::new(event, draw);
            let source = SoundPlay::new(event_sources, portions, stop.clone());
            let off_screen =
                at.is_some_and(|at| camera.is_none_or(|camera| !on_screen(camera, at)));
            let source = match event.low_pass {
                Some(share) if off_screen => source.muffled(share),
                _ => source,
            };
            let source = plays.add(source);
            let play = PlayingSound {
                sound: ask.sound,
                at,
                follows: ask.holder,
                volume,
                started: sounds.started,
            };
            let entity = commands.spawn((
                AudioPlayer(source),
                PlaybackSettings {
                    volume: start_volume(volume, play.at, sounds.mix.volumes),
                    speed,
                    spatial: play.at.is_some(),
                    ..PlaybackSettings::DESPAWN
                },
                Transform::default(),
                play,
            ));
            let entity = entity.id();
            live.push(LivePlay {
                entity,
                sound: ask.sound,
                started: sounds.started,
            });
            Some(StartedPlay { entity, stop })
        };
        for heard in run.take_heard() {
            start(PlayAsk {
                sound: heard.sound,
                at: heard.at,
                holder: None,
                source: heard.source,
            });
        }
        for asked in run.take_held() {
            if held.renew(asked.holder, asked.sound, asked.until) {
                continue;
            }
            let Ok(place) = places.get(asked.holder) else {
                continue;
            };
            let ask = PlayAsk {
                sound: asked.sound,
                at: place.translation(),
                holder: Some(asked.holder),
                source: asked.source,
            };
            if let Some(started) = start(ask) {
                held.add(HeldPlay {
                    holder: asked.holder,
                    sound: asked.sound,
                    play: started.entity,
                    stop: started.stop,
                    until: asked.until,
                });
            }
        }
    }

    /// Releases the held plays as the view's clock stands: a play past its time stops, and one
    /// whose holder is gone is cut (eva-and-sound.md, A loop is held).
    fn release(
        time: Res<'_, Time>,
        mut held: ResMut<'_, HeldPlays>,
        (playing, holders): (
            Query<'_, '_, (), With<PlayingSound>>,
            Query<'_, '_, (), With<GlobalTransform>>,
        ),
        mut commands: Commands<'_, '_>,
    ) {
        held.release(
            time.elapsed(),
            |play| playing.contains(play),
            |holder| holders.contains(holder),
            |play| commands.entity(play).despawn(),
        );
    }

    /// Sets each positional play's volume by its draw, its class, its fade from the listener and
    /// the zoom, and stands its emitter in its direction from the listener, a play that follows
    /// a holder at its holder's place while it stands; a flat play keeps the volume it started at
    /// (`start_volume`).
    fn mix(
        (book, sounds, hearing): (Res<'_, EffectBook>, Res<'_, MatchSounds>, Res<'_, Hearing>),
        mut positional: Query<'_, '_, (&mut PlayingSound, &mut SpatialAudioSink, &mut Transform)>,
        places: Query<'_, '_, &GlobalTransform, Without<PlayingSound>>,
    ) {
        let volumes = sounds.mix.volumes;
        for (mut play, mut sink, mut transform) in &mut positional {
            let followed = play.follows.and_then(|holder| places.get(holder).ok());
            if let (Some(at), Some(place)) = (&mut play.at, followed) {
                *at = place.translation();
            }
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

impl Sight<'_> {
    /// Whether the player sees `at` (eva-and-sound.md, A sound is heard where its player sees):
    /// everywhere of no vision or as a spectator; past the grid, nowhere, as no cell there is
    /// clear.
    fn sees(self, at: Vec3) -> bool {
        let (Some(fog), Some(seen)) = (self.fog, self.seen) else {
            return true;
        };
        fog.cell_at(at).is_some_and(|cell| seen.holds(cell))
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

/// Whether `at` stands in the view of the camera of `camera`, as `AudioManager::isOnScreen` asks
/// it of the view: in front of it, within its frame (eva-and-sound.md, A play off the screen is
/// muffled).
fn on_screen((camera, place): (&Camera, &GlobalTransform), at: Vec3) -> bool {
    camera.world_to_ndc(place, at).is_some_and(in_frame)
}

/// Whether a point at `ndc`, in normalized device coordinates, stands within the frame and in
/// front of the camera, between its reversed depth's far plane, 0, and its near plane, 1.
fn in_frame(ndc: Vec3) -> bool {
    ndc.x.abs() <= 1.0 && ndc.y.abs() <= 1.0 && ndc.z > 0.0 && ndc.z <= 1.0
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
