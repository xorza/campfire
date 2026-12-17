use std::num::{NonZeroU8, NonZeroU16};

use bevy::asset::AssetApp;
use bevy::ecs::world::World;
use campfire_client_files::{ClientFile, EffectsFile, SoundEvent};
use campfire_mode::{Offers, PlayerSlotPicks};
use campfire_sim::IdAllocator;

use super::*;
use crate::test_app;

/// A flat play starts at its draw times its class's volume, and a positional one silent, as the
/// mix sets it from the listener.
#[test]
fn a_flat_play_starts_at_its_volume_and_a_positional_one_silent() {
    let volumes = |flat| SoundVolumes {
        positional: 0.5,
        flat,
        music: 0.25,
    };
    let start = |volume, at, flat| start_volume(volume, at, volumes(flat));
    assert_eq!(start(0.5, None, 0.75), Volume::Linear(0.375));
    assert_eq!(start(0.25, None, 0.75), Volume::Linear(0.1875));
    assert_eq!(start(0.5, None, 1.0), Volume::Linear(0.5));
    assert_eq!(start(0.5, Some(Vec3::ZERO), 0.75), Volume::Linear(0.0));
}

#[test]
fn a_track_is_asked_for_at_its_first_play_and_kept() {
    let mut app = test_app::assets();
    app.init_asset::<AudioSource>();
    let assets = app.world().resource::<AssetServer>().clone();
    let paths = ["a", "b", "c"].map(|name| {
        let path = format!("client/music/{name}.mp3");
        PackagePath::parse(&path).unwrap()
    });
    let mut playlist = Playlist::of(&paths);
    assert_eq!((playlist.len(), playlist.asked()), (3, vec![]));
    // Its second track plays first: that one alone is asked for, and again gives the same handle.
    let second = playlist.handle(1, &assets);
    assert_eq!(playlist.asked(), [1]);
    assert_eq!(playlist.handle(1, &assets), second);
    let path = second.path().unwrap().to_string();
    assert_eq!(path, "package://0/client/music/b.mp3");
    // A round asks for each, the second not again.
    let round = [0, 1, 2].map(|track| playlist.handle(track, &assets));
    assert_eq!(playlist.asked(), [0, 1, 2]);
    assert_eq!(round[1], second);
    assert_ne!(round[0], round[2]);
    assert_eq!(Playlist::of(&[]).len(), 0);
}

/// A view app of the sounds of `effects`, an effects file, loud by half at a place, three
/// quarters flat.
fn sounds_app(effects: &str) -> App {
    let mut app = test_app::view();
    app.init_asset::<AudioSource>();
    let book = EffectBook::new(&EffectsFile::decode(effects.as_bytes()).unwrap());
    let assets = app.world().resource::<AssetServer>().clone();
    let files = |sound: &SoundEvent| {
        let files = sound.files.iter().map(|path| mode_audio(&assets, path));
        files.collect::<Box<[_]>>()
    };
    let mix = SoundFile {
        volumes: SoundVolumes {
            positional: 0.5,
            flat: 0.75,
            music: 1.0,
        },
        ..SoundFile::default()
    };
    app.insert_resource(MatchSounds {
        files: book.sounds().iter().map(files).collect(),
        picks: vec![FilePick::default(); book.sounds().len()],
        mix,
        voices: Vec::new(),
        promoted: None,
        playlist: None,
        track: 0,
        started: 0,
        dice: ViewDice::new(1),
    });
    app.insert_resource(ParticleRun::new(1));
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

/// Hears each sound of `names` at a place, runs the frame's play, and gives the plays alive, by
/// their ages.
fn played(app: &mut App, names: &[&'static str]) -> Vec<Alive> {
    for name in names {
        let heard = HeardAt {
            sound: id(app, name),
            at: Vec3::new(3.0, 0.0, 4.0),
            source: None,
        };
        app.world_mut().resource_mut::<ParticleRun>().hear(heard);
    }
    app.world_mut()
        .run_system_cached(SoundsPlugin::play)
        .unwrap();
    let ids = ["once", "newest", "shot"].map(|name| (id(app, name), name));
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

#[test]
fn the_music_plays_the_playlist_of_the_value_its_player_holds() {
    let name = |text: &str| DeclaredName::new(text).unwrap();
    let path = |text: &str| PackagePath::parse(text).unwrap();
    let choice = ChoiceData {
        name: campfire_values::TextId::new("choice-faction").unwrap(),
        offers: Offers::Values,
        unique: false,
        count: NonZeroU8::MIN,
        slot: None,
        values: ["america", "china"].map(name).into(),
    };
    let choices = BTreeMap::from([(name("faction"), choice)]);
    let usa = vec![
        path("client/music/usa_01.mp3"),
        path("client/music/silence60.mp3"),
    ];
    let music = Music {
        choice: name("faction"),
        playlists: BTreeMap::from([(name("america"), usa.clone())]),
    };
    // Player slot 0 holds America, player slot 1 China, of no playlist, player slot 2 none yet.
    let picks = MatchPicks::of_places(vec![0, 1, PlayerSlotPicks::NONE]);
    let played = |player_slot| held_tracks(&music, &choices, &picks, PlayerSlot::new(player_slot));
    assert_eq!(played(0), Some(&*usa));
    assert_eq!(played(1), Some(&[][..]));
    assert_eq!(played(2), None);
}
