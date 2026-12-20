use std::collections::BTreeSet;
use std::num::NonZeroU16;
use std::sync::Arc;
use std::time::Duration;

use bevy::asset::AssetApp;
use bevy::audio::Decodable;
use bevy::ecs::world::World;
use campfire_client_files::{ClientFile, EffectsFile, LifeShare, SoundPick, SoundWhen, UnitSound};
use campfire_common::Tick;
use campfire_geometry::Bounds;
use campfire_math::Num;
use campfire_mode::MapData;
use campfire_names::TagNames;
use campfire_navigation::RailLineData;
use campfire_sim::IdAllocator;
use campfire_units::{MapBook, MapPoint, WalkGoal};
use campfire_values::TagSet;

use super::*;
use crate::test_app;
use crate::view::sounds::event_files::EventSources;
use crate::view::sounds::play_portions::Portion;
use crate::view::sounds::type_sounds::SoundTest;

/// A flat play starts at its draw times its class's volume, the flat sounds' or the speech's, and
/// a positional one silent, as the mix sets it from the listener.
#[test]
fn a_flat_play_starts_at_its_volume_and_a_positional_one_silent() {
    let volumes = |flat| SoundVolumes {
        positional: 0.5,
        flat,
        speech: 0.25,
        music: 0.125,
    };
    let effect = |volume, at, flat| start_volume(volume, at, SoundClass::Effect, volumes(flat));
    assert_eq!(effect(0.5, None, 0.75), Volume::Linear(0.375));
    assert_eq!(effect(0.25, None, 0.75), Volume::Linear(0.1875));
    assert_eq!(effect(0.5, None, 1.0), Volume::Linear(0.5));
    assert_eq!(effect(0.5, Some(Vec3::ZERO), 0.75), Volume::Linear(0.0));
    let speech = start_volume(0.5, None, SoundClass::Speech, volumes(0.75));
    assert_eq!(speech, Volume::Linear(0.125));
}

/// A view app of the sounds of `effects`, an effects file, each file loaded, loud by half at a
/// place, three quarters flat, its listener at the origin, its clock at 0.
pub(super) fn sounds_app(effects: &str) -> App {
    let mut app = test_app::view();
    app.init_asset::<AudioSource>();
    app.init_asset::<SoundPlay>();
    app.init_resource::<HeldPlays>();
    app.init_resource::<Time<ViewClock>>();
    let book = EffectBook::new(&EffectsFile::decode(effects.as_bytes()).unwrap());
    let mut sources = app.world_mut().resource_mut::<Assets<AudioSource>>();
    let files: Vec<_> = (book.sounds().iter())
        .map(|sound: &SoundEvent| {
            EventFiles::of(sound, |path| {
                let bytes = path.as_str().as_bytes().into();
                AudioLoad::held(path.clone(), sources.add(AudioSource { bytes }))
            })
        })
        .collect();
    let mix = SoundFile {
        volumes: SoundVolumes {
            positional: 0.5,
            flat: 0.75,
            speech: 0.5,
            music: 1.0,
        },
        ..SoundFile::default()
    };
    app.insert_resource(MatchSounds {
        files,
        picks: vec![FilePick::default(); book.sounds().len()],
        shares: mix.volumes,
        mix,
        voices: Vec::new(),
        units: TypeSounds::default(),
        promoted: None,
        typed: None,
        started: 0,
        dice: ViewDice::new(1),
        mode: Vec::new(),
        volumes: vec![None; book.sounds().len()],
        announces: true,
        asked: AskedPlays::default(),
    });
    app.insert_resource(ParticleRun::new(1));
    app.insert_resource(Hearing {
        at: Vec3::ZERO,
        zoom: 1.0,
    });
    app.insert_resource(book);
    app
}

/// A play alive: its sound's name, its age, whether it plays at a place, and the volume it
/// started at.
type Alive = (&'static str, u64, bool, Volume);

/// The id of the sound of `name` in the effects of `app`.
fn id(app: &App, name: &str) -> SoundId {
    let name = DeclaredName::new(name).unwrap();
    let book = app.world().resource::<EffectBook>();
    book.sound_id(&name).unwrap()
}

/// Hears each sound of `names` at a place, and runs the frame's play.
fn hear(app: &mut App, names: &[&str]) {
    for name in names {
        let heard = HeardAt {
            sound: id(app, name),
            at: Vec3::new(3.0, 0.0, 4.0),
            source: None,
            follows: None,
        };
        app.world_mut().resource_mut::<ParticleRun>().hear(heard);
    }
    app.world_mut()
        .run_system_cached(SoundsPlugin::play)
        .unwrap();
}

/// Hears each sound of `names` at a place, runs the frame's play, and gives the plays alive, by
/// their ages.
fn played(app: &mut App, names: &[&'static str]) -> Vec<Alive> {
    hear(app, names);
    let book = app.world().resource::<EffectBook>();
    let ids: Vec<_> = CUED_NAMES
        .into_iter()
        .filter_map(|name| Some((book.sound_id(&DeclaredName::new(name)?)?, name)))
        .collect();
    let world = app.world_mut();
    let mut playing = world.query::<(&PlayingSound, &PlaybackSettings)>();
    let mut alive: Vec<Alive> = playing
        .iter(world)
        .map(|(play, settings)| {
            let (_, name) = ids.iter().find(|(id, _)| *id == play.sound).unwrap();
            assert_eq!(settings.spatial, play.at.is_some());
            (*name, play.started, play.at.is_some(), settings.volume)
        })
        .collect();
    alive.sort_by_key(|&(_, started, ..)| started);
    alive
}

#[test]
fn a_frames_play_starts_each_sound_its_limit_leaves_room_for_at_its_volume() {
    // Two flat sounds of one play at once, the second stopping its oldest for a new one, and a
    // sound at a place, of no limit.
    let effects = r#"
        step = 0.03125
        cap = 100

        [lists.all]
        sounds = ["once", "newest", "shot"]

        [sounds.once]
        files = ["client/sounds/once.wav"]
        volume = 0.5
        limit = { count = 1 }
        heard_by = "everyone"

        [sounds.newest]
        files = ["client/sounds/newest.wav"]
        volume = 1.0
        limit = { count = 1, interrupt = true }
        heard_by = "everyone"

        [sounds.shot]
        files = ["client/sounds/shot.wav"]
        volume = 0.5
        range = { full = 10.0, silent = 20.0 }
        heard_by = "everyone"
    "#;
    let mut app = sounds_app(effects);
    // A frame of no sound starts none.
    assert_eq!(played(&mut app, &[]), []);
    // Each plays: a flat one at its volume times the flat class's three quarters, the one at a
    // place silent, until the mix hears it.
    let all = ["once", "newest", "shot"];
    let (once, newest) = (Volume::Linear(0.375), Volume::Linear(0.75));
    let silent = Volume::Linear(0.0);
    assert_eq!(
        played(&mut app, &all),
        [
            ("once", 1, false, once),
            ("newest", 2, false, newest),
            ("shot", 3, true, silent)
        ]
    );
    // Each again the frame after: the first is full, and starts none; the second stops its
    // play for a new one; the third, of no limit, plays beside its first.
    assert_eq!(
        played(&mut app, &all),
        [
            ("once", 1, false, once),
            ("shot", 3, true, silent),
            ("newest", 4, false, newest),
            ("shot", 5, true, silent)
        ]
    );
}

#[test]
fn a_voice_plays_for_the_selections_first_unit_of_one_for_a_unit_the_player_trained_and_a_rise() {
    let effects = r#"
        step = 0.03125
        cap = 100

        [lists.all]
        sounds = ["hello", "made"]

        [sounds.hello]
        files = ["client/sounds/hello.wav"]
        volume = 1.0
        heard_by = "owner"

        [sounds.made]
        files = ["client/sounds/made.wav"]
        volume = 1.0
        heard_by = "owner"
    "#;
    // The client plays the second player slot, of the second team; the one type selects with
    // `hello` and is created with `made`, and has no voice of a move.
    let mut app = sounds_app(effects);
    test_app::play(&mut app);
    app.add_message::<SelectionVoice>();
    app.add_message::<LevelRise>();
    let [hello, made] = ["hello", "made"].map(|name| id(&app, name));
    app.world_mut().resource_mut::<MatchSounds>().voices = vec![TypeVoices {
        select: Some(hello),
        created: Some(made),
        ..TypeVoices::default()
    }];
    let voiced = |app: &mut App| {
        app.world_mut()
            .run_system_cached(SoundsPlugin::voice)
            .unwrap();
        let mut run = app.world_mut().resource_mut::<ParticleRun>();
        run.take_heard().collect::<Vec<_>>()
    };
    let mut ids = IdAllocator::default();
    let mut unit = |app: &mut App, player_slot: u8, at: Vec3, made: bool| {
        let id = ids.allocate();
        let owner = Owner::new(PlayerSlot::new(u32::from(player_slot)));
        let place = GlobalTransform::from_translation(at);
        let parts = (id, UnitType::new(0), place, owner, Team::new(player_slot));
        let mut unit = app.world_mut().spawn(parts);
        if made {
            unit.insert(MadeAt {
                producer: id,
                place: 0,
            });
        }
        id
    };
    let own = Some(SoundSource {
        owner: Some(PlayerSlot::new(1)),
        team: Team::new(1),
    });
    // A unit another player trained, and one of the player's that no producer made, as a match
    // starts with: no voice.
    unit(&mut app, 0, Vec3::new(1.0, 0.0, 1.0), true);
    let stood_at = Vec3::new(2.0, 0.0, 2.0);
    let stood = unit(&mut app, 1, stood_at, false);
    assert_eq!(voiced(&mut app), []);
    // One the player trained: its created voice, at its place, once.
    let made_at = Vec3::new(3.0, 0.0, 3.0);
    unit(&mut app, 1, made_at, true);
    let created = HeardAt {
        sound: made,
        at: made_at,
        source: own,
        follows: None,
    };
    assert_eq!(voiced(&mut app), [created]);
    assert_eq!(voiced(&mut app), []);
    // The selection's pick asks its first unit's select voice; a move, which the type has no
    // voice of, asks none.
    let world = app.world_mut();
    world.resource_mut::<Selection>().pick(&[stood], |_| None);
    world.write_message(SelectionVoice::Move);
    world.write_message(SelectionVoice::Select);
    let selected = HeardAt {
        sound: hello,
        at: stood_at,
        source: own,
        follows: None,
    };
    assert_eq!(voiced(&mut app), [selected]);
    // A rise of another player's unit, of a mode of no sound of a rise, plays none; of one, its
    // sound at where the unit stood, its owner's, as the game plays `UnitPromoted` at its object.
    let owner = Owner::new(PlayerSlot::new(0));
    let other = app.world_mut().spawn((owner, Team::new(0))).id();
    let rise = LevelRise {
        unit: other,
        at: Vec3::new(4.0, 0.0, 4.0),
    };
    app.world_mut().write_message(rise);
    assert_eq!(voiced(&mut app), []);
    app.world_mut().resource_mut::<MatchSounds>().promoted = Some(made);
    app.world_mut().write_message(rise);
    let promoted = HeardAt {
        sound: made,
        at: rise.at,
        source: Some(SoundSource {
            owner: Some(PlayerSlot::new(0)),
            team: Team::new(0),
        }),
        follows: None,
    };
    assert_eq!(voiced(&mut app), [promoted]);
}

#[test]
fn a_positional_play_is_heard_by_its_distance_and_the_zoom_from_its_direction() {
    // A listener at (1, 2, 3) of half the zoom, and a sound full to 10 m and silent at 20.
    let hearing = Hearing {
        at: Vec3::new(1.0, 2.0, 3.0),
        zoom: 0.5,
    };
    let range = SoundRange {
        full: 10.0,
        silent: 20.0,
    };
    let heard = |away: Vec3| Heard::of(hearing.at + away, range, hearing);
    let emitter = |away: Vec3| hearing.at + away;
    // At the listener: the zoom's half, from its own place.
    let here = Heard {
        share: 0.5,
        emitter: hearing.at,
    };
    assert_eq!(heard(Vec3::ZERO), here);
    // 10 m ahead, at its full range's end: the half, from half a meter ahead.
    let ahead = Heard {
        share: 0.5,
        emitter: emitter(Vec3::Z * 0.5),
    };
    assert_eq!(heard(Vec3::Z * 10.0), ahead);
    // 15 m to the side: 10 / 15 of it, times 1 − (5 / 10)⁴, times the half.
    let aside = Heard {
        share: 0.5 * (10.0 / 15.0 * (1.0 - 0.5_f32.powi(4))),
        emitter: emitter(Vec3::X * 0.5),
    };
    assert_eq!(heard(Vec3::X * 15.0), aside);
    // Past its range, 30 m below: none, from below.
    let past = Heard {
        share: 0.0,
        emitter: emitter(Vec3::NEG_Y * 0.5),
    };
    assert_eq!(heard(Vec3::NEG_Y * 30.0), past);
}

/// The listener follows a camera that moved, and a camera that stands writes nothing: with no
/// mix, the microphone is the camera's own place.
#[test]
fn the_listener_stands_again_only_as_the_camera_moves() {
    let mut world = World::new();
    world.insert_resource(Hearing {
        at: Vec3::ZERO,
        zoom: 0.5,
    });
    let at = Vec3::new(3.0, 10.0, 4.0);
    let camera = world.spawn((Camera3d::default(), GlobalTransform::from_translation(at)));
    let camera = camera.id();
    let ears = world.spawn((Ears, Transform::default())).id();
    let listened = |world: &mut World| {
        world.run_system_cached(SoundsPlugin::listen).unwrap();
        let hearing = world.resource_ref::<Hearing>();
        let ears = world.entity(ears).get_ref::<Transform>().unwrap();
        (
            *hearing,
            ears.translation,
            [hearing.last_changed(), ears.last_changed()],
        )
    };
    let (hearing, stood, first) = listened(&mut world);
    assert_eq!((hearing, stood), (Hearing { at, zoom: 1.0 }, at));
    let (hearing, stood, second) = listened(&mut world);
    assert_eq!(
        (hearing, stood, second),
        (Hearing { at, zoom: 1.0 }, at, first)
    );
    let moved = Vec3::new(5.0, 10.0, 4.0);
    *world.get_mut::<GlobalTransform>(camera).unwrap() = GlobalTransform::from_translation(moved);
    let (hearing, stood, third) = listened(&mut world);
    assert_eq!((hearing.at, stood), (moved, moved));
    assert_ne!(third, second);
}

#[test]
fn a_sound_fades_to_its_ranges_end_and_the_zoom_raises_a_near_camera() {
    // Full to 175 m and silent at 800: halfway, 487.5 m, 175 / 487.5 of the release's fall-off,
    // times the fade's 1 − (312.5 / 625)⁴ = 15/16; at 350 m, half, times 1 − (175 / 625)⁴.
    assert_eq!(fade(0.0, 175.0, 800.0), 1.0);
    assert_eq!(fade(175.0, 175.0, 800.0), 1.0);
    assert_eq!(fade(487.5, 175.0, 800.0), 175.0 / 487.5 * (15.0 / 16.0));
    assert_eq!(
        fade(350.0, 175.0, 800.0),
        0.5 * (1.0 - (175.0_f32 / 625.0).powi(4))
    );
    assert_eq!(fade(800.0, 175.0, 800.0), 0.0);
    assert_eq!(fade(5000.0, 175.0, 800.0), 0.0);
    // The zoom: all within 130 m, 1 − 0.2 from 425 m, and halfway, 277.5 m, 1 − 0.1.
    let zoom = ZoomBoost {
        near: 130.0,
        far: 425.0,
        boost: 0.25,
    };
    assert_eq!(
        [100.0, 277.5, 425.0, 900.0].map(|distance| zoom_volume(distance, zoom)),
        [1.0, 1.0 - 0.125, 0.75, 0.75]
    );
}

#[test]
fn the_microphone_stands_its_height_above_the_ground_or_its_share_of_the_way() {
    let listener = Listener {
        height: 50.0,
        share: 0.25,
    };
    let ground = Vec3::new(10.0, 4.0, -20.0);
    // A camera 400 m up and 300 m back: 50 m up is an eighth of the way, nearer than a quarter.
    let high = ground + Vec3::new(0.0, 400.0, 300.0);
    assert_eq!(
        microphone(ground, high, Some(listener)),
        ground + Vec3::new(0.0, 50.0, 37.5)
    );
    // A camera 100 m up: a quarter of the way, 25 m up, is nearer than 50 m.
    let low = ground + Vec3::new(0.0, 100.0, 80.0);
    assert_eq!(
        microphone(ground, low, Some(listener)),
        ground + Vec3::new(0.0, 25.0, 20.0)
    );
    // A camera below its height above the ground takes the share; a mode of no listener hears
    // at the camera.
    let near = ground + Vec3::new(0.0, 40.0, 40.0);
    assert_eq!(
        microphone(ground, near, Some(listener)),
        ground + Vec3::new(0.0, 10.0, 10.0)
    );
    assert_eq!(microphone(ground, high, None), high);
    // The plane at height 0 under a camera 10 m up looking down at 45°.
    let at = ground_plane(Vec3::new(0.0, 10.0, 0.0), Vec3::new(0.0, -1.0, -1.0));
    assert_eq!(at, Some(Vec3::new(0.0, 0.0, -10.0)));
    assert_eq!(ground_plane(Vec3::Y, Vec3::Y), None);
}

#[test]
fn a_pick_draws_never_the_last_file_again_of_more_than_two_or_takes_each_in_turn() {
    // Of three files, a draw of the last one drawn takes the next; of two, it stands.
    let mut pick = FilePick::default();
    assert_eq!(
        [1, 1, 2, 0].map(|drawn| pick.next(SoundPick::Random, 3, drawn)),
        [1, 2, 0, 1]
    );
    let mut two = FilePick::default();
    assert_eq!(
        [1, 1].map(|drawn| two.next(SoundPick::Random, 2, drawn)),
        [1, 1]
    );
    // In turn, from the first, whatever the draw.
    let mut turn = FilePick::default();
    assert_eq!(
        [2, 2, 2, 2].map(|drawn| turn.next(SoundPick::InTurn, 3, drawn)),
        [0, 1, 2, 0]
    );
}

/// The portions of a play of `event`, its first file the second, in turn after it, of `loops`, a
/// stop coming as the portion of place `stop_at` ends, none for none: each portion until the play
/// is done, at most 32.
fn portions(event: &str, loops: SoundLoops, stop_at: Option<usize>) -> Vec<Portion> {
    let text =
        format!("step = 0.03125\ncap = 100\n[sounds.it]\n{event}\nheard_by = \"everyone\"\n");
    let file = EffectsFile::decode(text.as_bytes()).unwrap();
    let event = &file.sounds()[&DeclaredName::new("it").unwrap()];
    let draw = PlayDraw {
        first: 1,
        loops,
        dice: ViewDice::new(7),
    };
    let mut play = PlayPortions::new(event, draw);
    let mut steps = Vec::new();
    while let Some(portion) = play.next(stop_at.is_some_and(|at| steps.len() > at)) {
        steps.push(portion);
        assert!(steps.len() <= 32, "a play that ends");
    }
    steps
}

#[test]
fn a_play_plays_its_attack_its_files_after_their_delay_for_its_loops_and_its_decay() {
    let twice = SoundLoops::Times(NonZeroU16::new(2).unwrap());
    // Three files in turn from the second, one of an attack and one of a decay, of no delay: the
    // attack, the second file and the third, the decay.
    let event = r#"files = ["client/sounds/a.wav", "client/sounds/b.wav", "client/sounds/c.wav"]
        attack = ["client/sounds/start.wav"]
        decay = ["client/sounds/stop.wav"]
        pick = "in_turn"
        volume = 1.0"#;
    let (attack, decay) = (Portion::Attack(0), Portion::Decay(0));
    let [b, c, a] = [1, 2, 0].map(Portion::File);
    assert_eq!(portions(event, twice, None), [attack, b, c, decay]);
    // Once, the second file alone between them.
    assert_eq!(portions(event, SoundLoops::ONCE, None), [attack, b, decay]);
    // Held, the files in turn until a stop, which lets the file playing end: a stop as the
    // fourth portion ends plays the decay after it.
    assert_eq!(
        portions(event, SoundLoops::Held, Some(3)),
        [attack, b, c, a, decay]
    );
    // A stop as the attack plays ends the loops once a file played.
    assert_eq!(
        portions(event, SoundLoops::Held, Some(0)),
        [attack, b, decay]
    );
    // A delay of exactly 40 ms waits before the attack and before each file but the first, a
    // stop as a wait ends playing the decay; a stop as the first wait ends ends the play.
    let delayed = format!("{event}\ndelay_ms = [40, 40]");
    let wait = Portion::Wait(Duration::from_millis(40));
    assert_eq!(
        portions(&delayed, twice, None),
        [wait, attack, b, wait, c, decay]
    );
    assert_eq!(
        portions(&delayed, SoundLoops::Held, Some(3)),
        [wait, attack, b, wait, decay]
    );
    assert_eq!(portions(&delayed, twice, Some(0)), [wait]);
    // Of no attack, no decay and no delay, the files alone.
    let bare = r#"files = ["client/sounds/a.wav", "client/sounds/b.wav", "client/sounds/c.wav"]
        pick = "in_turn"
        volume = 1.0"#;
    assert_eq!(portions(bare, twice, None), [b, c]);
    // A delay of 0 to 2 ms draws each of its three times, a draw of 0 waiting not at all.
    let drawn = format!("{bare}\ndelay_ms = [0, 2]");
    let many = SoundLoops::Times(NonZeroU16::new(12).unwrap());
    let waits: BTreeSet<_> = portions(&drawn, many, None)
        .into_iter()
        .filter_map(|portion| match portion {
            Portion::Wait(wait) => Some(wait.as_millis()),
            _ => None,
        })
        .collect();
    assert_eq!(waits, BTreeSet::from([1, 2]));
}

/// A WAV file of `samples`, 16-bit PCM, mono at 8 kHz.
fn wav(channels: u16, samples: &[i16]) -> AudioSource {
    let data = u32::try_from(samples.len() * 2).unwrap();
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16_u32.to_le_bytes());
    for half in [1_u16, channels] {
        bytes.extend_from_slice(&half.to_le_bytes());
    }
    for word in [8_000_u32, 16_000 * u32::from(channels)] {
        bytes.extend_from_slice(&word.to_le_bytes());
    }
    for half in [2 * channels, 16] {
        bytes.extend_from_slice(&half.to_le_bytes());
    }
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data.to_le_bytes());
    for sample in samples {
        bytes.extend_from_slice(&sample.to_le_bytes());
    }
    AudioSource {
        bytes: bytes.into(),
    }
}

#[test]
fn a_plays_source_chains_its_portions_samples_and_ends_at_a_stop() {
    let text = r#"step = 0.03125
        cap = 100
        [sounds.it]
        files = ["client/sounds/a.wav"]
        attack = ["client/sounds/start.wav"]
        decay = ["client/sounds/stop.wav"]
        delay_ms = [1, 1]
        volume = 1.0
        heard_by = "everyone""#;
    let file = EffectsFile::decode(text.as_bytes()).unwrap();
    let event = &file.sounds()[&DeclaredName::new("it").unwrap()];
    let sources = Arc::new(EventSources {
        files: Box::new([wav(1, &[1000, 2000])]),
        attack: Box::new([wav(1, &[3000])]),
        decay: Box::new([wav(1, &[4000])]),
    });
    let play = |loops, stop: &PlayStop| {
        let draw = PlayDraw {
            first: 0,
            loops,
            dice: ViewDice::new(3),
        };
        let portions = PlayPortions::new(event, draw);
        SoundPlay::new(Arc::clone(&sources), portions, stop.clone()).decoder()
    };
    // Once: a millisecond's silence at 48 kHz, then the attack's sample, the file's two and the
    // decay's, each a 16-bit sample over 2¹⁵, one after another with no gap.
    let samples: Vec<f32> = play(SoundLoops::ONCE, &PlayStop::default()).collect();
    let tail = [3000.0, 1000.0, 2000.0, 4000.0].map(|sample: f32| sample / 32_768.0);
    assert_eq!(samples.len(), 48 + 4);
    assert!(samples[..48].iter().all(|&sample| sample == 0.0));
    assert_eq!(samples[48..], tail);
    // Held, it plays its file again after each silence until a stop: stopped as its silence
    // waits, it plays nothing more; stopped after its attack, its file and its decay.
    let stop = PlayStop::default();
    let mut held = play(SoundLoops::Held, &stop);
    let first: Vec<f32> = held.by_ref().take(49).collect();
    assert_eq!(first[48], tail[0]);
    stop.stop();
    assert_eq!(held.collect::<Vec<_>>(), tail[1..]);
    let stopped = PlayStop::default();
    stopped.stop();
    let waited: Vec<f32> = play(SoundLoops::Held, &stopped).collect();
    assert_eq!(waited, [0.0; 48]);
}

#[test]
fn a_play_is_culled_far_or_unseen_and_one_off_the_screen_is_muffled() {
    // A grid of 2 by 2 cells of 1 m, its team seeing the first alone.
    let fog = MatchFog::of_cells(2, 2);
    let seen = CellBits::of_cells(4, &[0]);
    let sight = Sight {
        fog: Some(&fog),
        seen: Some(&seen),
    };
    assert!(sight.sees(Vec3::new(0.5, 3.0, 0.5)));
    assert!(!sight.sees(Vec3::new(1.5, 0.0, 0.5)));
    assert!(!sight.sees(Vec3::new(0.5, 0.0, 1.5)));
    // Past the grid no cell is clear; a spectator, or a mode of no vision, sees all.
    assert!(!sight.sees(Vec3::new(-0.5, 0.0, 0.5)));
    let spectator = Sight {
        seen: None,
        ..sight
    };
    assert!(spectator.sees(Vec3::new(1.5, 0.0, 0.5)));
    let blind = Sight { fog: None, ..sight };
    assert!(blind.sees(Vec3::new(1.5, 0.0, 0.5)));
    // From its range's end on, 20 m from the listener at the origin, a play that culls far plays
    // is culled, and one that culls unseen ones where its player does not see too; one that culls
    // none never is.
    let range = Some(SoundRange {
        full: 10.0,
        silent: 20.0,
    });
    let culls = |cull, at| SoundsPlugin::culls(cull, range, at, Vec3::ZERO, sight);
    let (seen, unseen) = (Vec3::new(0.5, 0.0, 0.5), Vec3::new(1.5, 0.0, 0.5));
    let (near, far) = (Vec3::new(0.0, 0.0, 19.9), Vec3::new(0.0, 0.0, 20.0));
    assert_eq!(
        [seen, unseen, near, far].map(|at| culls(SoundCull::Far, at)),
        [false, false, false, true]
    );
    assert_eq!(
        [seen, unseen, near, far].map(|at| culls(SoundCull::FarOrUnseen, at)),
        [false, true, true, true]
    );
    assert_eq!(
        [seen, unseen, near, far].map(|at| culls(SoundCull::Never, at)),
        [false; 4]
    );
    // On the screen: within the frame, in front of the far plane and not behind the near one.
    assert!(in_frame(Vec3::new(1.0, -1.0, 0.5)));
    assert!(in_frame(Vec3::new(0.0, 0.0, 1.0)));
    assert!(!in_frame(Vec3::new(1.01, 0.0, 0.5)));
    assert!(!in_frame(Vec3::new(0.0, -1.01, 0.5)));
    assert!(!in_frame(Vec3::new(0.0, 0.0, 0.0)));
    assert!(!in_frame(Vec3::new(0.0, 0.0, -0.5)));
    let text = r#"step = 0.03125
        cap = 100
        [sounds.it]
        files = ["client/sounds/a.wav"]
        volume = 1.0
        heard_by = "everyone""#;
    let file = EffectsFile::decode(text.as_bytes()).unwrap();
    let event = &file.sounds()[&DeclaredName::new("it").unwrap()];
    let play = |file: AudioSource, low_pass: Option<f32>| {
        let sources = Arc::new(EventSources {
            files: Box::new([file]),
            attack: Box::new([]),
            decay: Box::new([]),
        });
        let draw = PlayDraw {
            first: 0,
            loops: SoundLoops::ONCE,
            dice: ViewDice::new(3),
        };
        let play = SoundPlay::new(sources, PlayPortions::new(event, draw), PlayStop::default());
        let play = match low_pass {
            Some(share) => play.muffled(share),
            None => play,
        };
        play.decoder().collect::<Vec<f32>>()
    };
    let loud = 8000.0 / 32_768.0;
    let left = || wav(1, &[8000, 8000, 8000]);
    assert_eq!(play(left(), None), [loud; 3]);
    // At half of the highest frequency, a quarter of the rate, the cosine is 0 and the sine 1, so
    // the output is (x0 + 2 x1 + x2) / 4 of the last three samples; at a third of it, of a cosine
    // of 1/2 and a sine of √3/2, the first output is (1/4) / (1 + √3/2) = 1 − √3/2 of the sample.
    let heard = [0.25 * loud, 0.75 * loud, loud];
    assert_eq!(play(left(), Some(0.5)), heard);
    let third = play(left(), Some(1.0 / 3.0))[0] / loud;
    assert!((third - 0.133_974_6).abs() < 1e-6);
    // Each channel of a stereo file is heard as it would be alone.
    let right = wav(1, &[-4000, -4000, -4000]);
    assert_eq!(play(right, Some(0.5)), heard.map(|sample| -0.5 * sample));
    let both = wav(2, &[8000, -4000, 8000, -4000, 8000, -4000]);
    let pairs: Vec<f32> = heard.iter().flat_map(|l| [*l, -0.5 * l]).collect();
    assert_eq!(play(both, Some(0.5)), pairs);
}

#[test]
fn a_shot_holds_its_loop_which_stops_past_its_time_and_is_cut_as_its_holder_goes() {
    let effects = r#"
        step = 0.03125
        cap = 100

        [sounds.hum]
        files = ["client/sounds/hum.wav"]
        loops = "held"
        volume = 0.5
        range = { full = 10.0, silent = 20.0 }
        heard_by = "everyone"
        cull = "far"
    "#;
    let mut app = sounds_app(effects);
    let hum = id(&app, "hum");
    let holder = app
        .world_mut()
        .spawn(GlobalTransform::from_xyz(3.0, 0.0, 4.0))
        .id();
    let hold = |app: &mut App, until_ms| {
        let held = HeldAt {
            sound: hum,
            holder,
            source: None,
            until: Duration::from_millis(until_ms),
        };
        app.world_mut().resource_mut::<ParticleRun>().hold(held);
        app.world_mut()
            .run_system_cached(SoundsPlugin::play)
            .unwrap();
        let world = app.world_mut();
        let mut playing = world.query::<(Entity, &PlayingSound)>();
        let plays: Vec<_> = playing
            .iter(world)
            .map(|(entity, play)| (entity, *play))
            .collect();
        let held = world.resource::<HeldPlays>().plays();
        (plays, held)
    };
    // A shot starts the loop at its holder, which it follows; a later shot holds it longer and
    // starts none.
    let (plays, held) = hold(&mut app, 100);
    let [(play, playing)] = plays[..] else {
        panic!("one play: {plays:?}")
    };
    assert_eq!(playing.at, Some(Vec3::new(3.0, 0.0, 4.0)));
    assert_eq!(playing.follows, Some(holder));
    assert_eq!(held, [play]);
    let (plays, held) = hold(&mut app, 250);
    assert_eq!((plays.len(), held), (1, vec![play]));
    // The release stands it at its holder as the holder moves; from its range's end on, 20 m from
    // the listener, it is cut and forgotten, and a hold there starts none; back near, a hold
    // starts it again.
    let place_holder = |app: &mut App, x: f32| {
        *app.world_mut().get_mut::<GlobalTransform>(holder).unwrap() =
            GlobalTransform::from_xyz(x, 0.0, 0.0);
        app.world_mut()
            .run_system_cached(SoundsPlugin::release)
            .unwrap();
    };
    place_holder(&mut app, 19.0);
    let world = app.world_mut();
    let at = world.get::<PlayingSound>(play).unwrap().at;
    assert_eq!(at, Some(Vec3::new(19.0, 0.0, 0.0)));
    place_holder(&mut app, 20.0);
    assert!(app.world().get_entity(play).is_err());
    assert_eq!(app.world().resource::<HeldPlays>().plays(), []);
    let (plays, held) = hold(&mut app, 260);
    assert_eq!((plays, held), (vec![], vec![]));
    place_holder(&mut app, 5.0);
    let (plays, held) = hold(&mut app, 270);
    let [(again, _)] = plays[..] else {
        panic!("one play: {plays:?}")
    };
    assert_eq!(held, [again]);
    // Released at 250 ms it is held still, past it stopped and forgotten; its source stops after
    // its file, a stop the play's own source reads.
    let mut held = HeldPlays::default();
    let stop = PlayStop::default();
    let other = PlayStop::default();
    let [first, second, third] = [10, 11, 12].map(Entity::from_raw_u32).map(Option::unwrap);
    let [one, two] = [20, 21].map(Entity::from_raw_u32).map(Option::unwrap);
    let entry = |play, holder, stop: &PlayStop, until_ms| HeldPlay {
        holder,
        sound: hum,
        play,
        stop: stop.clone(),
        until: Duration::from_millis(until_ms),
    };
    held.add(entry(first, one, &stop, 250));
    held.add(entry(second, two, &other, 400));
    let all = |_: Entity| true;
    held.release(Duration::from_millis(250), all);
    assert_eq!(
        (held.plays(), stop.is_stopped()),
        (vec![first, second], false)
    );
    held.release(Duration::from_millis(251), all);
    assert_eq!((held.plays(), stop.is_stopped()), (vec![second], true));
    // A play gone of itself, as its holder's cut, is forgotten, not stopped.
    held.add(entry(third, one, &other, 400));
    held.release(Duration::ZERO, |play| play == second);
    assert_eq!((held.plays(), other.is_stopped()), (vec![second], false));
    // Its holder gone, the release cuts the play that follows it, and forgets it.
    app.world_mut().despawn(holder);
    app.world_mut()
        .run_system_cached(SoundsPlugin::release)
        .unwrap();
    assert!(app.world().get_entity(again).is_err());
    assert_eq!(app.world().resource::<HeldPlays>().plays(), []);
}

#[test]
fn a_units_sounds_hold_by_what_it_does_and_a_walks_life_is_the_one_it_started_at() {
    let effects = r#"
        step = 0.03125
        cap = 100

        [sounds.hum]
        files = ["client/sounds/hum.wav"]
        loops = "held"
        volume = 0.5
        heard_by = "everyone"

        [sounds.start]
        files = ["client/sounds/start.wav"]
        volume = 0.5
        heard_by = "everyone"
    "#;
    let book = EffectBook::new(&EffectsFile::decode(effects.as_bytes()).unwrap());
    let mut tags = TagNames::default();
    let burner = tags.names_mut().add("afterburner");
    let mut names = MatchNames::default();
    names.set_tags(tags);
    let name = |text: &str| DeclaredName::new(text).unwrap();
    let half = Num::from_bits(Num::ONE.to_bits() / 2);
    let (low, high) = (
        LifeShare::new(Num::ZERO, half),
        LifeShare::new(half, Num::ONE),
    );
    let sound = |sound: &str, when: SoundWhen, life: Option<LifeShare>| UnitSound {
        sound: name(sound),
        when,
        life,
    };
    // A hum while it lives above half its life, a start as it walks at half or below, a hum while
    // it moved within 100 ms or burns, a start as its turret turns, a hum while it burns, its
    // unknown tag left out, and a start as it dies; a sound the book lacks is left out.
    let unit_sounds = [
        sound("hum", SoundWhen::Lives, high),
        sound("start", SoundWhen::Walks, low),
        sound(
            "hum",
            SoundWhen::Moves {
                still_ms: 100,
                tags: vec![name("afterburner")],
            },
            None,
        ),
        sound("start", SoundWhen::Turns, None),
        sound(
            "hum",
            SoundWhen::Tags {
                tags: vec![name("afterburner"), name("unknown")],
            },
            None,
        ),
        sound("start", SoundWhen::Dead, None),
        sound("lost", SoundWhen::Lives, None),
    ];
    let types = [("tank", Some(&unit_sounds[..])), ("rock", None)];
    let types = TypeSounds::of(types.into_iter(), &book, &names);
    let [hum, start] = ["hum", "start"].map(|sound| book.sound_id(&name(sound)).unwrap());
    let sounds = types.of_type(0);
    let burning = TagSet::from_iter([burner]);
    assert_eq!(
        sounds.iter().map(|sound| sound.test).collect::<Vec<_>>(),
        [
            SoundTest::Lives,
            SoundTest::Walks,
            SoundTest::Moves {
                still: Duration::from_millis(100),
                tags: burning,
            },
            SoundTest::Turns,
            SoundTest::Tags(burning),
            SoundTest::Dead,
        ]
    );
    assert_eq!((types.of_type(1), types.of_type(2)), (&[][..], &[][..]));
    let held = |sound| UnitAsk {
        sound,
        play: UnitPlay::Held,
    };
    let once = |sound| UnitAsk {
        sound,
        play: UnitPlay::Once,
    };
    let quarters = |count: i64| Num::from_bits(Num::ONE.to_bits() * count / 4);
    let point = |x: i32| Some(WalkGoal::Point(Position::from((x, 0, 0)).get()));
    let no_rails = RailBook::default();
    let mut state = UnitSoundState::new(0);
    let mut step = |facts: SoundFacts| {
        let mut asks = Vec::new();
        state.step(sounds, (facts, &no_rails), &mut asks);
        asks
    };
    // At 0 ms, of three quarters of its life, standing: its hum.
    let at_0 = SoundFacts {
        now: Duration::ZERO,
        turning: Duration::from_millis(66),
        dead: false,
        life: Some([quarters(3), Num::ONE]),
        tags: TagSet::default(),
        goal: None,
        aim: Some([Num::ZERO, Num::ZERO]),
        place: Position::from((0, 0, 0)),
        rail: None,
    };
    assert_eq!(step(at_0), [held(hum)]);
    // At 50 ms it walks above half, which plays no start, moves, and turns its turret.
    let at_50 = SoundFacts {
        now: Duration::from_millis(50),
        goal: point(10),
        aim: Some([Num::ONE, Num::ZERO]),
        place: Position::from((1, 0, 0)),
        ..at_0
    };
    assert_eq!(step(at_50), [held(hum), held(hum), once(start)]);
    // At 100 ms, a quarter of its life left, its walk plays no start still, 50 ms after its move
    // and its turn: the hum of its move alone.
    let at_100 = SoundFacts {
        now: Duration::from_millis(100),
        life: Some([quarters(1), Num::ONE]),
        ..at_50
    };
    assert_eq!(step(at_100), [held(hum)]);
    // At 200 ms a new walk starts at a quarter, 150 ms after its move and its turn, burning.
    let at_200 = SoundFacts {
        now: Duration::from_millis(200),
        goal: point(20),
        tags: burning,
        ..at_100
    };
    assert_eq!(step(at_200), [once(start), held(hum), held(hum)]);
    // Dead at 300 ms, its death's start alone, once.
    let at_300 = SoundFacts {
        now: Duration::from_millis(300),
        dead: true,
        ..at_200
    };
    assert_eq!(step(at_300), [once(start)]);
    let at_400 = SoundFacts {
        now: Duration::from_millis(400),
        ..at_300
    };
    assert_eq!(step(at_400), []);
    // A walk into a unit is one walk as the unit moves, and another into another unit.
    let walks = TypeSounds::of(
        [("tank", Some(&[sound("start", SoundWhen::Walks, None)][..]))].into_iter(),
        &book,
        &names,
    );
    let mut ids = IdAllocator::default();
    let [first, second] = [ids.allocate(), ids.allocate()];
    let into = |unit, x: i32| {
        Some(WalkGoal::Into {
            unit,
            at: Position::from((x, 0, 0)).get(),
        })
    };
    let mut state = UnitSoundState::new(0);
    let goals = [
        into(first, 1),
        into(first, 2),
        into(second, 2),
        None,
        into(second, 2),
    ];
    let started = goals.map(|goal| {
        let mut asks = Vec::new();
        let facts = SoundFacts { goal, ..at_0 };
        state.step(walks.of_type(0), (facts, &no_rails), &mut asks);
        asks.len()
    });
    assert_eq!(started, [1, 0, 1, 0, 1]);
    // A railcar hums while its engine drives it on, starts as 100 ms or less of its wait at a
    // stop is left, and starts as its front passes a point that opens a stretch, on a rail of 10 m
    // along x and on 10 m along z, whose points open stretches at 0 and 10 m.
    let rails = TypeSounds::of(
        [(
            "train",
            Some(
                &[
                    sound("hum", SoundWhen::Hauls, None),
                    sound("start", SoundWhen::Departs { before_ms: 100 }, None),
                    sound("start", SoundWhen::PassesPoint, None),
                ][..],
            ),
        )]
        .into_iter(),
        &book,
        &names,
    );
    assert_eq!(
        rails
            .of_type(0)
            .iter()
            .map(|sound| sound.test)
            .collect::<Vec<_>>(),
        [
            SoundTest::Hauls,
            SoundTest::Departs {
                before: Duration::from_millis(100)
            },
            SoundTest::PassesPoint,
        ]
    );
    let bounds = Bounds::new([Num::ZERO, Num::ZERO], [Num::int(20), Num::int(20)]).unwrap();
    let map = MapBook::of(MapData::planar(bounds).sections(), None).unwrap();
    let line = RailLineData {
        points: [(0, 0), (10, 0), (10, 10)]
            .map(|(x, z)| MapPoint::ground(x, z))
            .to_vec(),
        closed: false,
        stops: Vec::new(),
        covered: Vec::new(),
    };
    let book_of_rails = RailBook::of_lines(&map, vec![line]);
    let mut state = UnitSoundState::new(0);
    let mut step = |rail: Option<RailFacts>| {
        let mut asks = Vec::new();
        let facts = SoundFacts { rail, ..at_0 };
        state.step(rails.of_type(0), (facts, &book_of_rails), &mut asks);
        asks
    };
    let run = |rail: u32, along: i64, hauls: bool, wait_left_ms: Option<u64>| {
        Some(RailFacts {
            front: RailFront {
                rail,
                along: Num::int(along),
            },
            hauls,
            wait_left: wait_left_ms.map(Duration::from_millis),
        })
    };
    // Its first step passed nothing; on from 5 to 11 m its front passes the point at 10 m.
    assert_eq!(step(run(0, 5, true, None)), [held(hum)]);
    assert_eq!(step(run(0, 11, true, None)), [held(hum), once(start)]);
    // Braked to a stop, 200 ms of its wait left; at 100 ms left it starts, once.
    assert_eq!(step(run(0, 12, false, Some(200))), []);
    assert_eq!(step(run(0, 12, false, Some(100))), [once(start)]);
    assert_eq!(step(run(0, 12, false, Some(33))), []);
    // A front on another rail passed no point of the last one's, and a unit on none hears none.
    assert_eq!(step(run(1, 15, false, None)), []);
    assert_eq!(step(None), []);
}

#[test]
fn a_limit_drops_a_play_past_its_count_or_stops_the_oldest() {
    let limit = |count, interrupt| {
        Some(SoundLimit {
            count: NonZeroU16::new(count).unwrap(),
            interrupt,
        })
    };
    // Two plays alive, at places 1 and 4, started 7th and 3rd.
    let same = [(1, 7), (4, 3)];
    assert_eq!(room(None, same.into_iter()), Room::Free);
    assert_eq!(room(limit(3, false), same.into_iter()), Room::Free);
    assert_eq!(room(limit(2, false), same.into_iter()), Room::Full);
    // Interrupting, the 3rd started stops; of none alive, a limit of one has room.
    assert_eq!(room(limit(2, true), same.into_iter()), Room::Oldest(4));
    assert_eq!(room(limit(1, true), [].into_iter()), Room::Free);
}

#[test]
fn a_sound_is_heard_by_its_owner_its_allies_its_enemies_or_everyone() {
    let (me, other) = (PlayerSlot::new(0), PlayerSlot::new(1));
    let (mine, friend, foe) = (Team::new(0), Team::new(1), Team::new(2));
    let relation = |team: Team| {
        Some(match team.index() {
            0 | 1 => Relation::Friendly,
            _ => Relation::Hostile,
        })
    };
    let source = |owner, team| Some(SoundSource { owner, team });
    let heard = |heard_by, source| hears(heard_by, source, Some(me), relation);
    // The owner's alone: the player's own unit's, not an ally's.
    assert!(heard(Hearers::Owner, source(Some(me), mine)));
    assert!(!heard(Hearers::Owner, source(Some(other), friend)));
    // Allies' but the owner's: an ally's, not the player's own nor an enemy's.
    assert!(heard(Hearers::Allies, source(Some(other), friend)));
    assert!(!heard(Hearers::Allies, source(Some(me), mine)));
    assert!(!heard(Hearers::Allies, source(Some(other), foe)));
    // Enemies': an enemy's alone; everyone's, any; a sound of no source, by anyone.
    assert!(heard(Hearers::Enemies, source(Some(other), foe)));
    assert!(!heard(Hearers::Enemies, source(Some(other), friend)));
    assert!(heard(Hearers::Everyone, source(None, foe)));
    assert!(heard(Hearers::Owner, None));
    // A spectator owns nothing.
    assert!(!hears(
        Hearers::Owner,
        source(Some(me), mine),
        None,
        relation
    ));
}

/// The mode's sounds of the cues' tests: `once`, flat, and `shot`, of a place, both of volume
/// 0.5; `newest`, a loop for as long as it is held; and the speeches `first` and `second`.
const CUED: &str = r#"
    step = 0.03125
    cap = 100

    [lists.all]
    sounds = ["once", "newest", "shot", "first", "second"]

    [sounds.once]
    files = ["client/sounds/once.wav"]
    volume = 0.5
    heard_by = "everyone"

    [sounds.newest]
    files = ["client/sounds/newest.wav"]
    volume = 1.0
    loops = "held"
    heard_by = "everyone"

    [sounds.shot]
    files = ["client/sounds/shot.wav"]
    volume = 0.5
    range = { full = 10.0, silent = 20.0 }
    heard_by = "everyone"
    cull = "far"

    [sounds.first]
    files = ["client/speech/first.wav"]
    volume = 1.0
    class = "speech"
    heard_by = "everyone"

    [sounds.second]
    files = ["client/speech/second.wav"]
    volume = 1.0
    class = "speech"
    heard_by = "everyone"
"#;

/// The sounds of `CUED`, in the order of their ids of the mode's.
const CUED_NAMES: [&str; 5] = ["once", "newest", "shot", "first", "second"];

/// The mode's id of the sound `name` of `CUED`.
fn mode_id(name: &str) -> ModeSoundId {
    let at = CUED_NAMES.iter().position(|of| *of == name);
    ModeSoundId::at(at.unwrap())
}

/// A cue of a sound of `CUED`, at `at`, flat for none.
fn sound_cue(name: &str, at: Option<campfire_math::Vec3>) -> Cue {
    Cue::Sound {
        sound: mode_id(name),
        at,
    }
}

/// An app of the sounds of `CUED`, each the mode's, at tick 40 of 10 a second, whose client comes
/// to hold the match's `cues`, and the match's entity of them.
fn cued_app(cues: MatchCues) -> (App, Entity) {
    let mut app = sounds_app(CUED);
    let mode = CUED_NAMES.map(|name| Some(id(&app, name)));
    app.world_mut().resource_mut::<MatchSounds>().mode = mode.into();
    app.insert_resource(SimTick::new(Tick::new(40)));
    test_app::at_rate(&mut app, 10);
    let entity = app.world_mut().spawn(cues).id();
    (app, entity)
}

/// Gives the match's cues `cues`, plays them, and gives the plays alive: each one's sound, its
/// age, whether at a place, and the volume it started at.
fn cued(app: &mut App, entity: Entity, cues: &[Cue]) -> Vec<Alive> {
    let world = app.world_mut();
    if !cues.is_empty() {
        let mut held = world.get_mut::<MatchCues>(entity).unwrap();
        for &cue in cues {
            held.hold(cue, Tick::new(40));
        }
    }
    world.run_system_cached(SoundsPlugin::mode_cues).unwrap();
    played(app, &[])
}

/// Mixes the match's sounds by `mix`.
fn mix_by(app: &mut App, entity: Entity, mix: MatchMix) {
    let world = app.world_mut();
    world.entity_mut(entity).insert(mix);
    world.run_system_cached(SoundsPlugin::mode_mix).unwrap();
}

#[test]
fn the_modes_cues_play_each_once_past_those_the_client_held_at_its_mix() {
    // The client first holds the cues with a play of 11 ticks ago, more than a second, which it
    // missed, and one of a second, which it plays.
    let mut cues = MatchCues::default();
    cues.hold(sound_cue("once", None), Tick::new(29));
    cues.hold(sound_cue("newest", None), Tick::new(30));
    let (mut app, entity) = cued_app(cues);
    let first = cued(&mut app, entity, &[]);
    assert_eq!(first, [("newest", 1, false, Volume::Linear(0.75))]);
    let stop = [Cue::StopSound(mode_id("newest"))];
    assert_eq!(cued(&mut app, entity, &stop), []);
    // Two plays past it, flat, `shot` too, each once, at 0.5 times the flat class's 0.75.
    let (flat, silent) = (Volume::Linear(0.375), Volume::Linear(0.0));
    let both = [sound_cue("shot", None), sound_cue("once", None)];
    let started = [("shot", 2, false, flat), ("once", 3, false, flat)];
    assert_eq!(cued(&mut app, entity, &both), started);
    assert_eq!(cued(&mut app, entity, &[]), started);
    // `shot` at a place within its range plays there; past it, not at all.
    let at = |x| Some(campfire_math::Vec3::new(Num::int(x), Num::ZERO, Num::ZERO));
    let placed = [sound_cue("shot", at(5)), sound_cue("shot", at(25))];
    let alive = cued(&mut app, entity, &placed);
    assert_eq!(alive[2..], [("shot", 4, true, silent)]);
    // `once` at a volume of 2 in place of its 0.5 plays at 2 times 0.75, at most 1; `shot` at
    // 0.25 plays at 0.25 times 0.75; with the effects' part at a half, half of that.
    let quarter = Num::ONE / Num::int(4);
    let mix = MatchMix::default()
        .with_sound(mode_id("once"), Num::int(2))
        .with_sound(mode_id("shot"), quarter);
    mix_by(&mut app, entity, mix.clone());
    let alive = cued(&mut app, entity, &both);
    let loud = Volume::Linear(1.0);
    let quiet = Volume::Linear(0.1875);
    assert_eq!(
        alive[3..],
        [("shot", 5, false, quiet), ("once", 6, false, loud)]
    );
    let half = mix.with_part(MixPart::Effects, Num::ONE / Num::int(2));
    mix_by(&mut app, entity, half);
    let alive = cued(&mut app, entity, &both);
    let quieter = Volume::Linear(0.09375);
    let quiet_loud = Volume::Linear(0.75);
    assert_eq!(
        alive[5..],
        [("shot", 7, false, quieter), ("once", 8, false, quiet_loud)]
    );
    // One of a volume of 0 starts no play, and at its event's again it does.
    mix_by(
        &mut app,
        entity,
        MatchMix::default().with_sound(mode_id("once"), Num::ZERO),
    );
    assert_eq!(
        cued(&mut app, entity, &both)[7..],
        [("shot", 9, false, flat)]
    );
    mix_by(&mut app, entity, MatchMix::default());
    let alive = cued(&mut app, entity, &both);
    assert_eq!(
        alive[8..],
        [("shot", 10, false, flat), ("once", 11, false, flat)]
    );
    // A load puts a match of no mix in place of one that silenced `once` and the announcer.
    let silent = MatchMix::default()
        .with_sound(mode_id("once"), Num::ZERO)
        .with_announcer(false);
    mix_by(&mut app, entity, silent);
    assert!(!app.world().resource::<MatchSounds>().announces);
    app.world_mut().despawn(entity);
    let world = app.world_mut();
    let entity = world.spawn(MatchCues::default()).id();
    world.run_system_cached(SoundsPlugin::mode_mix).unwrap();
    assert!(world.resource::<MatchSounds>().announces);
    let once = [sound_cue("once", None)];
    assert_eq!(
        cued(&mut app, entity, &once)[10..],
        [("once", 12, false, flat)]
    );
}

#[test]
fn a_stop_ends_a_sounds_plays_and_a_silenced_stop_those_at_no_volume() {
    let (mut app, entity) = cued_app(MatchCues::default());
    let all = ["once", "newest", "shot"].map(|name| sound_cue(name, None));
    assert_eq!(cued(&mut app, entity, &all).len(), 3);
    let names = |alive: &[Alive]| alive.iter().map(|&(name, ..)| name).collect::<Vec<_>>();
    let alive = cued(&mut app, entity, &[Cue::StopSound(mode_id("newest"))]);
    assert_eq!(names(&alive), ["once", "shot"]);
    // A sound asked and stopped in one tick never starts.
    let brief = [sound_cue("newest", None), Cue::StopSound(mode_id("newest"))];
    assert_eq!(names(&cued(&mut app, entity, &brief)), ["once", "shot"]);
    // `shot` at no volume plays on, unheard, until the silenced stop.
    let silenced = MatchMix::default().with_sound(mode_id("shot"), Num::ZERO);
    mix_by(&mut app, entity, silenced);
    assert_eq!(names(&cued(&mut app, entity, &[])), ["once", "shot"]);
    let alive = cued(&mut app, entity, &[Cue::StopSilenced]);
    assert_eq!(names(&alive), ["once"]);
}

#[test]
fn a_speech_alone_stops_the_speeches_before_it_and_refuses_those_after() {
    let (mut app, entity) = cued_app(MatchCues::default());
    let names = |alive: &[Alive]| alive.iter().map(|&(name, ..)| name).collect::<Vec<_>>();
    let speech = |name| Cue::Speech(mode_id(name));
    // Two speeches over each other, and a flat sound.
    let over = [
        sound_cue("first", None),
        sound_cue("second", None),
        sound_cue("once", None),
    ];
    let alive = cued(&mut app, entity, &over);
    assert_eq!(names(&alive), ["first", "second", "once"]);
    // A sound of another class asked alone plays as any, and refuses none after it.
    let alive = cued(&mut app, entity, &[speech("shot")]);
    assert_eq!(names(&alive), ["first", "second", "once", "shot"]);
    // A speech alone ends both, and not the sounds; while it plays, a speech of either kind is
    // refused, and a sound is not.
    let alive = cued(&mut app, entity, &[speech("second")]);
    assert_eq!(names(&alive), ["once", "shot", "second"]);
    let refused = [
        speech("first"),
        sound_cue("first", None),
        sound_cue("once", None),
    ];
    let alive = cued(&mut app, entity, &refused);
    assert_eq!(names(&alive), ["once", "shot", "second", "once"]);
    // Once it is stopped, the speech after it in the same tick plays.
    let next = [Cue::StopSound(mode_id("second")), sound_cue("first", None)];
    let alive = cued(&mut app, entity, &next);
    assert_eq!(names(&alive), ["once", "shot", "once", "first"]);
}

#[test]
fn a_speech_waits_for_its_files_and_a_sound_does_not() {
    let (mut app, entity) = cued_app(MatchCues::default());
    // The files of `first`, a speech, and of `once` loading still, as none of this app's load.
    let [first, once] = ["first", "once"].map(|name| id(&app, name));
    let assets = app.world().resource::<AssetServer>().clone();
    for sound in [first, once] {
        let event = app.world().resource::<EffectBook>().sound(sound).clone();
        let loading = EventFiles::of(&event, |path| {
            let pending = assets.add_async(std::future::pending::<
                Result<AudioSource, std::convert::Infallible>,
            >());
            AudioLoad::held(path.clone(), pending)
        });
        app.world_mut().resource_mut::<MatchSounds>().files[sound.index()] = loading;
    }
    let cues = [Cue::Speech(mode_id("first")), sound_cue("once", None)];
    assert_eq!(cued(&mut app, entity, &cues), []);
    let asked = |app: &App| {
        let sounds = app.world().resource::<MatchSounds>();
        sounds
            .asked
            .asks()
            .iter()
            .map(|ask| ask.sound)
            .collect::<Vec<_>>()
    };
    assert_eq!(asked(&app), [first]);
    // It is alone as it waits: another speech is refused.
    assert_eq!(cued(&mut app, entity, &[sound_cue("second", None)]), []);
    // Its files loaded, it plays.
    let event = app.world().resource::<EffectBook>().sound(first).clone();
    let mut sources = app.world_mut().resource_mut::<Assets<AudioSource>>();
    let loaded = EventFiles::of(&event, |path| {
        let bytes = path.as_str().as_bytes().into();
        AudioLoad::held(path.clone(), sources.add(AudioSource { bytes }))
    });
    app.world_mut().resource_mut::<MatchSounds>().files[first.index()] = loaded;
    let half = Volume::Linear(0.5);
    assert_eq!(cued(&mut app, entity, &[]), [("first", 1, false, half)]);
    assert_eq!(asked(&app), []);
}

#[test]
fn each_letter_of_a_caption_plays_its_sound() {
    let (mut app, _) = cued_app(MatchCues::default());
    let letters = |app: &mut App, count: usize| {
        for _ in 0..count {
            app.world_mut().write_message(CaptionTyped);
        }
        app.world_mut()
            .run_system_cached(SoundsPlugin::captions)
            .unwrap();
        played(app, &[]).len()
    };
    app.add_message::<CaptionTyped>();
    // None of a mode of no such sound.
    assert_eq!(letters(&mut app, 2), 0);
    let once = id(&app, "once");
    app.world_mut().resource_mut::<MatchSounds>().typed = Some(once);
    assert_eq!(letters(&mut app, 2), 2);
    assert_eq!(letters(&mut app, 0), 2);
}

#[test]
fn a_pause_stills_the_plays_of_a_place_and_those_before_it() {
    let effects = r#"
        step = 0.03125
        cap = 100
        [sounds.hum]
        files = ["client/sounds/a.wav"]
        volume = 1.0
        range = { full = 10.0, silent = 100.0 }
        heard_by = "everyone"
    "#;
    let mut app = sounds_app(effects);
    let starts_still = |app: &mut App| {
        hear(app, &["hum"]);
        let world = app.world_mut();
        let mut plays = world.query::<(&PlayingSound, &PlaybackSettings)>();
        let newest = plays.iter(world).max_by_key(|(play, _)| play.started);
        newest.expect("a play").1.paused
    };
    assert!(!starts_still(&mut app));
    app.world_mut().resource_mut::<Time<Virtual>>().pause();
    assert!(starts_still(&mut app));
    let play = |at, started| PlayingSound {
        sound: id(&app, "hum"),
        at,
        follows: None,
        kept: 1.0,
        started,
    };
    // Four plays started before the pause: the fourth is stilled, the fifth, a voice's, plays.
    let pause = MatchPause { started: 4 };
    assert!(pause.stills(&play(None, 4)));
    assert!(!pause.stills(&play(None, 5)));
    assert!(pause.stills(&play(Some(Vec3::ZERO), 4)));
    assert!(pause.stills(&play(Some(Vec3::ZERO), 5)));
}
