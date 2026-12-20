use std::collections::BTreeMap;
use std::num::NonZeroUsize;

use bevy::app::{App, Plugin, PostStartup, Update};
use bevy::asset::{AssetPath, AssetServer, Assets, Handle};
use bevy::audio::{
    AddAudioSource, AudioPlayer, AudioSink, AudioSinkPlayback, AudioSource, PlaybackSettings,
    SpatialAudioSink, SpatialListener, Volume,
};
use bevy::camera::{Camera, Camera3d};
use bevy::ecs::change_detection::{DetectChanges, DetectChangesMut, Ref};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::message::MessageReader;
use bevy::ecs::query::{Added, Allow, Has, With, Without};
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::schedule::common_conditions::resource_exists;
use bevy::ecs::system::{Commands, Local, Query, Res, ResMut, Single};
use bevy::math::Vec3;
use bevy::time::{Time, Virtual};
use bevy::transform::components::{GlobalTransform, Transform};
use campfire_actions::PublicTimers;
use campfire_client_files::{
    Hearers, Listener, SoundClass, SoundCull, SoundEvent, SoundFile, SoundLimit, SoundLoops,
    SoundRange, SoundVolumes, Whose, ZoomBoost,
};
use campfire_combat::TurretAim;
use campfire_common::{DeclaredName, PlayerSlot};
use campfire_host::ReceivedTick;
use campfire_mode::{ChoiceData, Cue, MatchCues, MatchMix, MatchPicks, MixPart, ModeSoundId};
use campfire_names::MatchNames;
use campfire_navigation::{OnRail, RailBook, RailDrive, RailRun};
use campfire_players::Player;
use campfire_production::{MadeAt, PlayerPower};
use campfire_sim::{EntityIndex, MatchRate, Position, SimTick, Unpredicted};
use campfire_units::{Dead, Destination, Leaving, Life, Owner, TypeOriginBook};
use campfire_values::{NameId, PackageIndex, PackagePath, Relation, Team, UnitTags, UnitType};
use campfire_vision::{CellBits, SeenCells};
use tracing::error;

use crate::client_packages::ClientPackages;
use crate::own_player::OwnPlayer;
use crate::player_settings;
use crate::selection::{Selection, SelectionSystems, SelectionVoice};
use crate::view::captions::CaptionTyped;
use crate::view::client_data::ClientLoad;
use crate::view::drawing::DrawingOf;
use crate::view::effects::effect_book::{EffectBook, SoundId};
use crate::view::effects::particle_run::{HeardAt, HeldAt, ParticleRun, SoundSource};
use crate::view::float_num::FloatNum;
use crate::view::fog::MatchFog;
use crate::view::ground_heights::GroundHeights;
use crate::view::level_rise::LevelRise;
use crate::view::minimap::radar_events::AttackMarked;
use crate::view::new_cues::NewCues;
use crate::view::package_source::PackageAssets;
use crate::view::sounds::asked_plays::{AskedBy, AskedPlay, AskedPlays};
use crate::view::sounds::audio_load::AudioLoad;
use crate::view::sounds::event_files::EventFiles;
use crate::view::sounds::file_pick::FilePick;
use crate::view::sounds::held_plays::{HeldPlay, HeldPlays};
use crate::view::sounds::match_announcer::{AnnounceFrame, MatchAnnouncer};
use crate::view::sounds::music_player::MusicPlayer;
use crate::view::sounds::play_portions::{PlayDraw, PlayPortions};
use crate::view::sounds::sound_play::{PlayStop, SoundPlay};
use crate::view::sounds::timer_watch::PlayerTimers;
use crate::view::sounds::type_sounds::{TypeSounds, UnitPlay};
use crate::view::sounds::unit_sound_state::{
    RailFacts, RailFront, SoundFacts, UnitAsk, UnitSoundState,
};
use crate::view::view_clock::ViewClock;
use crate::view::view_dice::ViewDice;
use crate::view::view_systems::ViewSystems;

mod announcer_queue;
mod asked_plays;
mod audio_load;
mod event_files;
mod file_pick;
mod held_plays;
mod low_pass;
mod match_announcer;
mod music_player;
mod play_portions;
mod playlist;
mod sound_play;
mod timer_watch;
mod type_sounds;
mod unit_sound_state;

/// The match's sounds (02-engine-core.md, The client plays by Bevy's audio; 02-engine-core.md, A
/// sound falls off as the release game's and fades to its range's end; 02-engine-core.md, The
/// listener is the game's microphone; 02-engine-core.md, A look names its voices;
/// 02-engine-core.md, Music by a choice; 02-engine-core.md, A play is its portions;
/// 02-engine-core.md, A loop is held; 02-engine-core.md, A unit's sound follows what it does;
/// 02-engine-core.md, An announcer tells the player's events): each sound an effect, a fire, a
/// voice, a unit or the announcer plays, or a holder holds, starts once the frame's
/// effects ran, if its player hears it there, its files loaded and its limit leaves room, its first
/// file as its pick draws it, at a volume and a pitch drawn of its ranges, and plays its portions;
/// a held one follows its holder, stops past its time and is cut as its holder goes; a positional
/// one sounds from its place, its volume following the listener each frame by its fade and the
/// zoom, and is cut past its range where its sound culls it; a flat one sounds at its volume; and
/// the music plays the
/// playlist of the player's pick, one track after another, from its first again after its last.
#[derive(Debug)]
pub(crate) struct SoundsPlugin;

/// The match's sounds: each sound's files, by the sound's id, the turn of each sound of files in
/// turn and the first file each play of it drew last, the mode's sound file, each type's voices and
/// sounds, the sound of a unit's rise and of a caption's letter, the plays started, which order them
/// by age, the dice of the draws, and what the mode's scripts mix and cue (03-game-scripting.md, A
/// mode's sounds are its declared ones): each of its sounds, by its id, none for one the effects
/// lack, the volume of each sound in place of its event's, by the sound's id, and of each class,
/// whether the announcer speaks, and the plays asked.
#[derive(Resource, Debug)]
struct MatchSounds {
    files: Vec<EventFiles>,
    picks: Vec<FilePick>,
    mix: SoundFile,
    voices: Vec<TypeVoices>,
    units: TypeSounds,
    promoted: Option<SoundId>,
    typed: Option<SoundId>,
    started: u64,
    dice: ViewDice,
    mode: Vec<Option<SoundId>>,
    volumes: Vec<Option<f32>>,
    shares: SoundVolumes,
    announces: bool,
    asked: AskedPlays,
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
/// none for none, the share of its sound's volume its draw kept, and the count of plays before it,
/// its age.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
struct PlayingSound {
    sound: SoundId,
    at: Option<Vec3>,
    follows: Option<Entity>,
    kept: f32,
    started: u64,
}

/// A play to start: its sound, its place, none for a play flat whatever its sound, as an
/// announcement's, whether it is held, by its holder or by the mode until it stops it, so one that
/// loops for as long as it is held loops, the entity whose place it follows, none for none, the unit
/// it plays for, and who asked it, none for the frame's effects, voices and units.
#[derive(Debug, Clone, Copy, PartialEq)]
struct PlayAsk {
    sound: SoundId,
    at: Option<Vec3>,
    held: bool,
    follows: Option<Entity>,
    source: Option<SoundSource>,
    by: Option<AskedBy>,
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

/// What a unit holds that its sounds test: its life, its tags, its destination, whether it is
/// dead, its turret's aim, its place, and its player and team.
type UnitSoundParts<'w, 's> = Query<
    'w,
    's,
    (
        Option<&'static Life>,
        &'static UnitTags,
        Option<&'static Destination>,
        Has<Dead>,
        Option<&'static TurretAim>,
        &'static Position,
        (Option<&'static Owner>, Option<&'static Team>),
        Option<(&'static OnRail, &'static RailRun)>,
    ),
    Allow<Unpredicted>,
>;

/// The roots of the drawings of units of sounds: each one's entity, its unit, its place and its
/// unit's sounds' state.
type SoundingRoots<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static DrawingOf,
        &'static GlobalTransform,
        &'static mut UnitSoundState,
    ),
>;

/// The players' public cooldowns: each one's player, its team and its cooldowns.
type PlayerTimerRows<'w, 's> =
    Query<'w, 's, (&'static Player, &'static Team, &'static PublicTimers), Allow<Unpredicted>>;

/// The match's one entity, by its cues, with its mix, none before the first.
type MatchMixes<'w, 's> =
    Query<'w, 's, (Ref<'static, MatchCues>, Option<Ref<'static, MatchMix>>), Allow<Unpredicted>>;

/// What says whether a play is heard, and whether it starts still: the player, the fog, where the
/// listener hears from, and the frame's time, which a pause stops.
type Listening<'w, 's> = (
    OwnPlayer<'w, 's>,
    Option<Res<'w, MatchFog>>,
    Res<'w, Hearing>,
    Res<'w, Time<Virtual>>,
);

/// The cameras of the world's view, the one a play off the screen is muffled by.
type ViewCameras<'w, 's> =
    Query<'w, 's, (&'static Camera, &'static GlobalTransform), With<Camera3d>>;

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

/// A pause of the match, with the count of plays started before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct MatchPause {
    started: u64,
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
        app.add_message::<CaptionTyped>();
        app.insert_resource(Hearing {
            at: Vec3::ZERO,
            zoom: 1.0,
        });
        app.add_systems(PostStartup, Self::load.before(ClientLoad::drop));
        app.add_observer(MatchAnnouncer::lose);
        app.add_systems(
            Update,
            (
                Self::listen,
                Self::mode_mix.run_if(resource_exists::<MatchSounds>),
                // A mode of no effects holds no sound of theirs: its looks name none, and it plays
                // its music alone.
                (
                    (
                        Self::voice,
                        Self::unit_sounds,
                        Self::announce
                            .run_if(resource_exists::<MatchAnnouncer>)
                            .run_if(resource_exists::<MatchRate>),
                        Self::mode_cues,
                        Self::captions,
                        Self::play,
                        Self::release,
                        Self::mix,
                        Self::pause,
                    )
                        .chain()
                        .run_if(resource_exists::<EffectBook>),
                    (MusicPlayer::play, MusicPlayer::mix).chain(),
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

impl MatchPause {
    /// Whether it stills `play`: one of a place, or one that played as it began; a flat one
    /// started since answers the player, as a voice does.
    const fn stills(self, play: &PlayingSound) -> bool {
        play.at.is_some() || play.started <= self.started
    }
}

impl MatchSounds {
    /// The volume of `sound`, of `event`: the mode's in place of the event's, where it set one.
    fn volume(&self, sound: SoundId, event: &SoundEvent) -> f32 {
        self.volumes[sound.index()].unwrap_or(event.volume)
    }
}

impl SoundsPlugin {
    /// Loads each sound's files, each type's voices and the announcer, of the effects the effects'
    /// load read, none in a mode of no effects, which still plays its music; logs a choice or a
    /// value of the music or the announcer the mode lacks, which no player picks.
    fn load(
        (load, packages): (Res<'_, ClientLoad>, Res<'_, ClientPackages>),
        book: Option<Res<'_, EffectBook>>,
        (origins, names): (Res<'_, TypeOriginBook>, Res<'_, MatchNames>),
        assets: Res<'_, AssetServer>,
        mut commands: Commands<'_, '_>,
    ) {
        let book = book.as_deref();
        let sounds = book.map_or(&[][..], EffectBook::sounds);
        let files = sounds
            .iter()
            .map(|sound| {
                let mut files = EventFiles::of(sound, |path| AudioLoad::of(path.clone()));
                if sound.class == SoundClass::Effect {
                    files.ask(&assets);
                }
                files
            })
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
        let choices = &packages.packages.data().choices;
        if let Some(music) = &load.sound.music {
            unknown_values(choices, "music", &music.choice, music.playlists.keys());
        }
        if let Some(announcer) = &load.sound.announcer {
            let values = (announcer.announcements.iter()).flat_map(|told| told.voices.keys());
            unknown_values(choices, "announcer", &announcer.choice, values);
        }
        let units = book.map_or_else(TypeSounds::default, |book| {
            let types = origins.iter().map(|(_, origin)| {
                let look = load.of(origin.package).units.units().get(&*origin.name);
                (&*origin.name, look.map(|look| &*look.sounds))
            });
            TypeSounds::of(types, book, &names)
        });
        let named = |of: &str, name: &DeclaredName| {
            let id = book.and_then(|book| book.sound_id(name));
            if id.is_none() {
                let sound = name.as_str();
                error!(of, sound, "a sound is none of the effects file's");
            }
            id
        };
        let promoted = (load.sound.promoted.as_ref()).and_then(|name| named("a rise", name));
        let typed = (load.sound.typed.as_ref()).and_then(|name| named("a caption", name));
        let mode = (packages.packages.data().sounds.iter())
            .map(|name| named("the mode", name))
            .collect();
        if let (Some(announcer), Some(book)) = (&load.sound.announcer, book) {
            commands.insert_resource(MatchAnnouncer::of(announcer, book, &names));
        }
        commands.spawn((Ears, SpatialListener::new(EAR_GAP), Transform::default()));
        let pieces = &packages.packages.data().music;
        commands.insert_resource(MusicPlayer::new(&load.sound, pieces));
        let volumes = player_settings::volumes(&load.settings, load.sound.volumes);
        commands.insert_resource(MatchSounds {
            files,
            picks: vec![FilePick::default(); sounds.len()],
            mix: SoundFile {
                volumes,
                ..load.sound.clone()
            },
            voices,
            units,
            promoted,
            typed,
            started: 0,
            dice: ViewDice::new(0x5eed_50da),
            mode,
            volumes: vec![None; sounds.len()],
            shares: volumes,
            announces: true,
            asked: AskedPlays::default(),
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
                    follows: None,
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
                    follows: None,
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
                follows: None,
            });
        }
    }

    /// Steps the sounds of each drawn unit of a type of them, its state added to its drawing's root
    /// as the root comes, and asks their plays at the root, following it: one held while its sound
    /// holds, and one played once as its sound starts to hold (02-engine-core.md, A unit's sound
    /// follows what it does; 02-engine-core.md, A turret turns for two ticks).
    fn unit_sounds(
        (time, rate, received): (
            Res<'_, Time<ViewClock>>,
            Res<'_, MatchRate>,
            Res<'_, ReceivedTick>,
        ),
        rails: Res<'_, RailBook>,
        (sounds, mut run): (Res<'_, MatchSounds>, ResMut<'_, ParticleRun>),
        (drawn, mut roots): (
            Query<'_, '_, (Entity, &DrawingOf), Added<DrawingOf>>,
            SoundingRoots<'_, '_>,
        ),
        (types, units): (
            Query<'_, '_, &UnitType, Allow<Unpredicted>>,
            UnitSoundParts<'_, '_>,
        ),
        mut commands: Commands<'_, '_>,
        mut asks: Local<'_, Vec<UnitAsk>>,
    ) {
        for (root, &DrawingOf(unit)) in &drawn {
            let Ok(unit_type) = types.get(unit) else {
                continue;
            };
            if !sounds.units.of_type(unit_type.index()).is_empty() {
                commands
                    .entity(root)
                    .insert(UnitSoundState::new(unit_type.index()));
            }
        }
        let now = time.elapsed();
        let turning = rate.length() * 2;
        for (root, &DrawingOf(unit), place, mut state) in &mut roots {
            let Ok((life, tags, destination, dead, aim, &position, (owner, team), rail)) =
                units.get(unit)
            else {
                continue;
            };
            let rail = rail.map(|(on, run)| RailFacts {
                front: RailFront {
                    rail: on.rail(),
                    along: run.front,
                },
                hauls: run.drive == RailDrive::Accelerates,
                wait_left: match (run.drive, received.get()) {
                    (RailDrive::Waits(until), Some(newest)) => {
                        until.since(newest).map(|left| rate.lasts(left))
                    }
                    _ => None,
                },
            });
            let facts = SoundFacts {
                now,
                turning,
                dead,
                life: life.map(|life| [life.current(), life.max()]),
                tags: tags.tags,
                goal: destination.copied().and_then(Destination::goal),
                aim: aim.map(|aim| [aim.angle(), aim.pitch()]),
                place: position,
                rail,
            };
            asks.clear();
            let type_sounds = sounds.units.of_type(state.type_at());
            state
                .bypass_change_detection()
                .step(type_sounds, (facts, &rails), &mut asks);
            let source = team.map(|&team| SoundSource {
                owner: owner.map(|owner| owner.player_slot()),
                team,
            });
            for ask in &*asks {
                match ask.play {
                    UnitPlay::Held => run.hold(HeldAt {
                        sound: ask.sound,
                        holder: root,
                        source,
                        until: now,
                    }),
                    UnitPlay::Once => run.hear(HeardAt {
                        sound: ask.sound,
                        at: place.translation(),
                        source,
                        follows: Some(root),
                    }),
                }
            }
        }
    }

    /// Tells the announcer the frame's events, of the player's own alone, a spectator hearing none
    /// (02-engine-core.md, An announcement tells what its player's client sees): the value the
    /// player holds of its choice, once it holds one; each attack the minimap marked on a unit of
    /// the player's; whether its power is short; and every player's public cooldowns, each whose
    /// it is to the player, an enemy's for a hostile one's and an ally's for another's, as `Eva`
    /// counts a neutral one an ally.
    fn announce(
        (own, tick, rate): (OwnPlayer<'_, '_>, Res<'_, SimTick>, Res<'_, MatchRate>),
        (picks, packages): (
            Query<'_, '_, &MatchPicks, Allow<Unpredicted>>,
            Res<'_, ClientPackages>,
        ),
        (players, units): (
            PlayerTimerRows<'_, '_>,
            Query<'_, '_, &UnitTags, Allow<Unpredicted>>,
        ),
        (mut attacks, playing): (MessageReader<'_, '_, AttackMarked>, Query<'_, '_, &AskedBy>),
        (mut announcer, mut sounds): (ResMut<'_, MatchAnnouncer>, ResMut<'_, MatchSounds>),
    ) {
        let Some(own_slot) = own.player_slot() else {
            return;
        };
        if !announcer.is_voiced()
            && let Ok(picks) = picks.single()
        {
            let choices = &packages.packages.data().choices;
            if let Some(value) = picks.value(choices, own_slot, announcer.choice()) {
                announcer.voice(value.clone());
            }
        }
        for attack in attacks.read() {
            if let Ok(tags) = units.get(attack.unit) {
                announcer.attacked(tags.tags);
            }
        }
        let timers = players.iter().map(|(player, &team, timers)| {
            let player = player.player_slot();
            let whose = if player == own_slot {
                Whose::Own
            } else if own.relation_to(team) == Some(Relation::Hostile) {
                Whose::Enemy
            } else {
                Whose::Ally
            };
            PlayerTimers {
                player,
                whose,
                timers,
            }
        });
        let under_way = |by| sounds.asked.holds(by) || playing.iter().any(|&of| of == by);
        let frame = AnnounceFrame {
            now: tick.start(),
            rate: *rate,
            short: own.power().is_some_and(PlayerPower::is_short),
            speaks: sounds.announces,
            speaking: under_way(AskedBy::Announcer),
            timers,
        };
        // One told while a speech plays alone is not heard.
        let alone = under_way(AskedBy::ModeAlone);
        let told = announcer.hear(frame, &mut sounds.dice);
        if let Some(sound) = told.filter(|_| !alone) {
            sounds.asked.ask(AskedPlay {
                sound,
                at: None,
                by: AskedBy::Announcer,
            });
        }
    }

    /// Takes the match's mix as it changes, and as the client comes to hold the match, at its join
    /// or after a load (03-game-scripting.md, A mode's sounds are its declared ones): the volume of each sound and of each class, each flat play's volume set again by
    /// them, and whether the announcer speaks.
    fn mode_mix(
        (book, mix): (Option<Res<'_, EffectBook>>, MatchMixes<'_, '_>),
        mut sounds: ResMut<'_, MatchSounds>,
        mut flat: Query<'_, '_, (&PlayingSound, &mut AudioSink)>,
    ) {
        let Ok((cues, mix)) = mix.single() else {
            return;
        };
        if !cues.is_added() && !mix.as_ref().is_some_and(DetectChanges::is_changed) {
            return;
        }
        let unmixed = MatchMix::default();
        let mix = mix.as_deref().unwrap_or(&unmixed);
        let sounds = &mut *sounds;
        sounds.volumes.fill(None);
        for held in mix.sounds() {
            if let Some(sound) = sounds.mode[held.sound.index()] {
                sounds.volumes[sound.index()] = Some(held.volume.float());
            }
        }
        sounds.shares = class_shares(sounds.mix.volumes, mix);
        sounds.announces = mix.announces();
        let Some(book) = book else {
            return;
        };
        for (play, mut sink) in &mut flat {
            let event = book.sound(play.sound);
            let volume = sounds.volume(play.sound, event) * play.kept;
            sink.set_volume(start_volume(volume, None, event.class, sounds.shares));
        }
    }

    /// Plays each new cue of the match's (03-game-scripting.md, A cue plays once): asks a sound's
    /// play, and a speech's alone, which ends every speech playing or asked, and while which no
    /// other speech is asked, where a sound of another class plays as any; ends each play of a
    /// sound it stops, or of those at a volume of 0.
    fn mode_cues(
        (book, mut cues): (Res<'_, EffectBook>, NewCues<'_, '_>),
        mut sounds: ResMut<'_, MatchSounds>,
        playing: Query<'_, '_, (Entity, &PlayingSound, Option<&AskedBy>)>,
        mut commands: Commands<'_, '_>,
    ) {
        let mut cues = cues.read().peekable();
        if cues.peek().is_none() {
            return;
        }
        let sounds = &mut *sounds;
        let speaks = |sound| book.sound(sound).class == SoundClass::Speech;
        let mut alone = sounds.asked.alone().or_else(|| {
            let alone = |by: Option<&AskedBy>| by == Some(&AskedBy::ModeAlone);
            let found = playing.iter().find(|&(.., by)| alone(by));
            found.map(|(_, play, _)| play.sound)
        });
        let mut stop = |asked: &mut AskedPlays, goes: &dyn Fn(SoundId) -> bool| {
            asked.drop_where(goes);
            for (entity, ..) in playing.iter().filter(|(_, play, _)| goes(play.sound)) {
                commands.entity(entity).try_despawn();
            }
        };
        let sound_of = |sound: ModeSoundId| sounds.mode[sound.index()];
        for cue in cues {
            match cue {
                Cue::Sound { sound, .. } | Cue::Speech(sound) => {
                    let Some(sound) = sound_of(sound) else {
                        continue;
                    };
                    let speech = speaks(sound);
                    if speech && alone.is_some() {
                        continue;
                    }
                    let mut ask = AskedPlay {
                        sound,
                        at: None,
                        by: AskedBy::Mode,
                    };
                    if let Cue::Sound { at, .. } = cue {
                        ask.at = at.map(|at| Vec3::new(at.x.float(), at.y.float(), at.z.float()));
                    } else if speech {
                        stop(&mut sounds.asked, &speaks);
                        ask.by = AskedBy::ModeAlone;
                        alone = Some(sound);
                    }
                    sounds.asked.ask(ask);
                }
                Cue::StopSound(sound) => {
                    if let Some(sound) = sound_of(sound) {
                        stop(&mut sounds.asked, &|of| of == sound);
                        alone = alone.filter(|&alone| alone != sound);
                    }
                }
                Cue::StopSilenced => {
                    let volumes = &sounds.volumes;
                    let silenced = |of: SoundId| volumes[of.index()] == Some(0.0);
                    stop(&mut sounds.asked, &silenced);
                    alone = alone.filter(|&alone| !silenced(alone));
                }
                Cue::Mark { .. } | Cue::Shake { .. } | Cue::Tremor(_) => {}
            }
        }
    }

    /// Asks the sound of a caption's letter for each that came (03-game-scripting.md, A caption is
    /// the match's).
    fn captions(
        mut typed: MessageReader<'_, '_, CaptionTyped>,
        mut sounds: ResMut<'_, MatchSounds>,
    ) {
        for CaptionTyped in typed.read() {
            if let Some(sound) = sounds.typed {
                sounds.asked.ask(AskedPlay {
                    sound,
                    at: None,
                    by: AskedBy::Mode,
                });
            }
        }
    }

    /// Starts each sound asked, once a speech's files load, each the frame's effects, fires, voices
    /// and units played, and each a holder holds that plays for it no more, that the player hears
    /// there, its files loaded, and its limit leaves room for among the plays alive and those the
    /// frame started, the oldest of an interrupting sound stopped in its place; a play its holder
    /// holds still it holds to the later time.
    fn play(
        (own, fog, hearing, frame): Listening<'_, '_>,
        (book, mut run): (Res<'_, EffectBook>, ResMut<'_, ParticleRun>),
        (mut sounds, mut held): (ResMut<'_, MatchSounds>, ResMut<'_, HeldPlays>),
        (assets, sources, mut plays): (
            Res<'_, AssetServer>,
            Res<'_, Assets<AudioSource>>,
            ResMut<'_, Assets<SoundPlay>>,
        ),
        (playing, places, cameras): (
            Query<'_, '_, (Entity, &PlayingSound)>,
            Query<'_, '_, &GlobalTransform>,
            ViewCameras<'_, '_>,
        ),
        mut commands: Commands<'_, '_>,
        (mut live, mut ready): (Local<'_, Vec<LivePlay>>, Local<'_, Vec<AskedPlay>>),
    ) {
        if run.is_silent() && sounds.asked.is_empty() {
            return;
        }
        {
            let MatchSounds { asked, files, .. } = &mut *sounds;
            asked.take_ready(&mut ready, |sound| {
                book.sound(sound).class == SoundClass::Speech
                    && files[sound.index()].is_loading(&assets, &sources)
            });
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
            let silenced = sounds.volumes[ask.sound.index()] == Some(0.0);
            if silenced || !hears(event.heard_by, ask.source, own.player_slot(), relation) {
                return None;
            }
            let at = ask.at.filter(|_| event.range.is_some());
            if let Some(at) = at
                && Self::culls(event.cull, event.range, at, hearing.at, sight)
            {
                return None;
            }
            // A sound whose files have not loaded is not heard: late, it would be wrong.
            let event_sources = sounds.files[ask.sound.index()].sources(&assets, &sources)?;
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
            let kept = 1.0 - event.loss * loss;
            let volume = sounds.volume(ask.sound, event) * kept;
            let rate = sounds.dice.share();
            let [low, high] = event.pitch;
            let speed = low + (high - low) * rate;
            sounds.started += 1;
            let loops = match event.loops {
                SoundLoops::Held if !ask.held => SoundLoops::ONCE,
                loops => loops,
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
                follows: ask.follows,
                kept,
                started: sounds.started,
            };
            let mut entity = commands.spawn((
                AudioPlayer(source),
                PlaybackSettings {
                    volume: start_volume(volume, play.at, event.class, sounds.shares),
                    speed,
                    spatial: play.at.is_some(),
                    paused: frame.is_paused() && play.at.is_some(),
                    ..PlaybackSettings::DESPAWN
                },
                Transform::default(),
                play,
            ));
            if let Some(by) = ask.by {
                entity.insert(by);
            }
            let entity = entity.id();
            live.push(LivePlay {
                entity,
                sound: ask.sound,
                started: sounds.started,
            });
            Some(StartedPlay { entity, stop })
        };
        for AskedPlay { sound, at, by } in ready.drain(..) {
            start(PlayAsk {
                sound,
                at,
                held: by != AskedBy::Announcer,
                follows: None,
                source: None,
                by: Some(by),
            });
        }
        for heard in run.take_heard() {
            start(PlayAsk {
                sound: heard.sound,
                at: Some(heard.at),
                held: false,
                follows: heard.follows,
                source: heard.source,
                by: None,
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
                at: Some(place.translation()),
                held: true,
                follows: Some(asked.holder),
                source: asked.source,
                by: None,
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

    /// Whether a play of a sound of `cull` and `range` at `at` goes unheard as it starts, the
    /// listener at `listener` and its player seeing by `sight` (02-engine-core.md, A sound is not
    /// heard past its range or where its player does not see): from its range's end on, of a sound
    /// that culls far plays, as `SoundManager::canPlayNow` culls one at its `MaxRange`; and where
    /// its player does not see, of a sound that culls unseen ones.
    fn culls(
        cull: SoundCull,
        range: Option<SoundRange>,
        at: Vec3,
        listener: Vec3,
        sight: Sight<'_>,
    ) -> bool {
        let far = || range.is_some_and(|range| at.distance(listener) >= range.silent);
        match cull {
            SoundCull::Never => false,
            SoundCull::Far => far(),
            SoundCull::FarOrUnseen => far() || !sight.sees(at),
        }
    }

    /// Ends the plays that end as the view's clock stands: stands each play that follows an entity
    /// at the entity's place, and cuts it as the entity goes, as `processPlayingList` stops a play
    /// that lost its object's place; cuts a positional one from its range's end on, of a sound that
    /// culls far plays, as `MilesAudioManager::processPlayingList` stops a play its distance
    /// silences (02-engine-core.md, A sound is not heard past its range or where its player does
    /// not see); and releases the held plays: one past its time stops, its holder's cut forgotten
    /// (02-engine-core.md, A loop is held).
    fn release(
        (time, book, hearing): (
            Res<'_, Time<ViewClock>>,
            Res<'_, EffectBook>,
            Res<'_, Hearing>,
        ),
        mut held: ResMut<'_, HeldPlays>,
        mut playing: Query<'_, '_, (Entity, &mut PlayingSound)>,
        places: Query<'_, '_, &GlobalTransform, Without<PlayingSound>>,
        mut commands: Commands<'_, '_>,
        mut cut: Local<'_, Vec<Entity>>,
    ) {
        cut.clear();
        for (entity, mut play) in &mut playing {
            let followed = play.follows.map(|followed| places.get(followed));
            let gone = match (followed, &mut play.at) {
                (Some(Ok(place)), Some(at)) => {
                    *at = place.translation();
                    false
                }
                (Some(Ok(_)), None) | (None, _) => false,
                (Some(Err(_)), _) => true,
            };
            let event = book.sound(play.sound);
            let far = play
                .at
                .zip(event.range)
                .is_some_and(|(at, range)| at.distance(hearing.at) >= range.silent);
            if gone || (far && event.cull != SoundCull::Never) {
                commands.entity(entity).despawn();
                cut.push(entity);
            }
        }
        held.release(time.elapsed(), |play| {
            playing.contains(play) && !cut.contains(&play)
        });
    }

    /// Sets each positional play's volume by its sound's, its draw, its class, its fade from the
    /// listener and the zoom, at most 1, and stands its emitter in its direction from the listener;
    /// a flat play keeps the volume it started at (`start_volume`).
    fn mix(
        (book, sounds, hearing): (Res<'_, EffectBook>, Res<'_, MatchSounds>, Res<'_, Hearing>),
        mut positional: Query<'_, '_, (&PlayingSound, &mut SpatialAudioSink, &mut Transform)>,
    ) {
        let volumes = sounds.shares;
        for (play, mut sink, mut transform) in &mut positional {
            let (Some(at), Some(range)) = (play.at, book.sound(play.sound).range) else {
                continue;
            };
            let heard = Heard::of(at, range, *hearing);
            let volume = sounds.volume(play.sound, book.sound(play.sound)) * play.kept;
            let volume = (volume * volumes.positional * heard.share).min(1.0);
            sink.set_volume(Volume::Linear(volume));
            transform.translation = heard.emitter;
        }
    }

    /// Pauses the match's plays while the match stands, and plays them on as it runs again
    /// (02-engine-core.md, A pause stills the match's sounds).
    fn pause(
        (frame, sounds): (Res<'_, Time<Virtual>>, Res<'_, MatchSounds>),
        mut pause: Local<'_, Option<MatchPause>>,
        plays: Query<'_, '_, (&PlayingSound, Option<&AudioSink>, Option<&SpatialAudioSink>)>,
    ) {
        if !frame.is_paused() && pause.is_none() {
            return;
        }
        *pause = frame.is_paused().then(|| {
            pause.unwrap_or(MatchPause {
                started: sounds.started,
            })
        });
        for (play, flat, positional) in &plays {
            let stilled = pause.is_some_and(|pause| pause.stills(play));
            let turn = |sink: &dyn AudioSinkPlayback| {
                if stilled && !sink.is_paused() {
                    sink.pause();
                } else if !stilled && sink.is_paused() {
                    sink.play();
                }
            };
            if let Some(sink) = flat {
                turn(sink);
            }
            if let Some(sink) = positional {
                turn(sink);
            }
        }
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
    /// Whether the player sees `at` (02-engine-core.md, A sound is not heard past its range or
    /// where its player does not see): everywhere of no vision or as a spectator; past the grid,
    /// nowhere, as no cell there is clear.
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
/// it of the view: in front of it, within its frame (02-engine-core.md, A play off the screen is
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

/// The volume a play of the draw `volume` of a sound of `class` starts at: a flat one's own, its
/// draw times its class's of `volumes`, the flat sounds' or the speech's, at most 1, as OpenAL
/// clamps a source's gain to its `AL_MAX_GAIN` of 1, which only a change of its sound's volume
/// changes while it plays; one at the place `at` none, until the mix hears it from the listener
/// (02-engine-core.md, The speech is a class of its own; 03-game-scripting.md, A mode's sounds are
/// its declared ones).
fn start_volume(volume: f32, at: Option<Vec3>, class: SoundClass, volumes: SoundVolumes) -> Volume {
    let share = match class {
        SoundClass::Effect => volumes.flat,
        SoundClass::Speech => volumes.speech,
    };
    match at {
        Some(_) => Volume::Linear(0.0),
        None => Volume::Linear((volume * share).min(1.0)),
    }
}

/// The volume each class plays at: its of `volumes` times its part's of the match's `mix`, the
/// effects' part both the positional and the flat sounds'.
fn class_shares(volumes: SoundVolumes, mix: &MatchMix) -> SoundVolumes {
    let part = |part| mix.part(part).float();
    SoundVolumes {
        positional: volumes.positional * part(MixPart::Effects),
        flat: volumes.flat * part(MixPart::Effects),
        speech: volumes.speech * part(MixPart::Speech),
        music: volumes.music * part(MixPart::Music),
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

/// Logs the choice `choice` of `of`, the music or the announcer, if the mode's `choices` lack it,
/// else each of its `values` its choice lacks, which no player picks.
fn unknown_values<'a>(
    choices: &BTreeMap<DeclaredName, ChoiceData>,
    of: &str,
    choice: &DeclaredName,
    values: impl Iterator<Item = &'a DeclaredName>,
) {
    let named = choice.as_str();
    let Some(data) = choices.get(choice) else {
        error!(of, choice = named, "a sound names no choice of the mode");
        return;
    };
    for value in values.filter(|value| !data.values.contains(value)) {
        let value = value.as_str();
        error!(
            of,
            choice = named,
            value,
            "a sound names no value of its choice"
        );
    }
}

#[cfg(test)]
mod tests;
