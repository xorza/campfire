use std::num::NonZeroU8;
use std::slice::from_ref;
use std::sync::Arc;

use bevy::app::App;
use bevy::asset::AssetApp;
use campfire_client_files::ModeMusic;
use campfire_common::Tick;
use campfire_mode::{ModeMusicId, Offers, PlayerSlotPicks};
use campfire_test_packages::TestMode;
use campfire_values::TextId;

use super::*;
use crate::test_app;
use crate::view::sounds::tests;

#[test]
fn the_music_plays_the_playlist_of_the_value_its_player_holds() {
    let name = |text: &str| DeclaredName::new(text).unwrap();
    let path = |text: &str| PackagePath::parse(text).unwrap();
    let choice = ChoiceData {
        name: TextId::new("choice-faction").unwrap(),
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

/// The music playing, from the first started: its file, its rise, and its volume as it starts.
fn playing(app: &mut App) -> Vec<(String, Duration, Volume)> {
    app.world_mut()
        .run_system_cached(MusicPlayer::play)
        .unwrap();
    let world = app.world_mut();
    let mut playing = world.query::<(&AudioPlayer, &PlaybackSettings, &PlayingMusic)>();
    let playing = playing.iter(world).map(|(player, settings, music)| {
        let path = player.0.path().unwrap().path().display().to_string();
        (path, music.rise.lasts, settings.volume)
    });
    playing.collect()
}

#[test]
fn the_music_the_mode_sets_plays_in_place_of_what_played_again_and_again_until_silence() {
    let mut app = tests::sounds_app("step_s = 0.03125\ncap = 100\n");
    app.init_asset::<AudioSource>();
    test_app::play(&mut app);
    test_app::at_rate(&mut app, 30);
    app.insert_resource(ClientPackages::of(&Arc::new(TestMode::Lane.packages())));
    let name = |text: &str| DeclaredName::new(text).unwrap();
    let piece = |text: &str, volume| ModeMusic {
        file: PackagePath::parse(text).unwrap(),
        volume,
    };
    let file = SoundFile {
        mode_music: BTreeMap::from([
            (name("calm"), piece("client/music/calm.mp3", 0.5)),
            (name("storm"), piece("client/music/storm.mp3", 1.0)),
        ]),
        ..SoundFile::default()
    };
    // `lost` is none of the file's: silence.
    let names = ["calm", "storm", "lost"].map(name);
    app.insert_resource(MusicPlayer::new(&file, &names));
    // Nothing is set, and the file gives no playlist.
    assert_eq!(playing(&mut app), []);
    let set = |app: &mut App, entity: Entity, at: Option<usize>, since: u64| {
        app.world_mut().entity_mut(entity).insert(MatchMusic {
            music: at.map(ModeMusicId::at),
            since: Tick::new(since),
            rise: Ticks::new(60),
            fall: Ticks::new(30),
        });
    };
    // Set to rise over 60 ticks of 30 a second, 2 s: silent as it starts.
    let entity = app.world_mut().spawn(MatchCues::default()).id();
    set(&mut app, entity, Some(0), 1);
    let rise = Duration::from_secs(2);
    let silent = Volume::Linear(0.0);
    let calm = ("0/client/music/calm.mp3".to_owned(), rise, silent);
    assert_eq!(playing(&mut app), from_ref(&calm));
    let one = |app: &mut App| {
        let world = app.world_mut();
        let mut playing = world.query_filtered::<Entity, With<PlayingMusic>>();
        playing.single(world).unwrap()
    };
    // It plays on while the match's music stands as set; a play that ends plays again at once,
    // with no rise, at its volume of 0.5.
    let first = one(&mut app);
    assert_eq!(playing(&mut app), from_ref(&calm));
    assert_eq!(one(&mut app), first);
    app.world_mut().despawn(first);
    let again = (calm.0.clone(), Duration::ZERO, Volume::Linear(0.5));
    assert_eq!(playing(&mut app), [again]);
    // The same piece set again starts again, and another takes its place.
    let second = one(&mut app);
    set(&mut app, entity, Some(0), 2);
    assert_eq!(playing(&mut app), from_ref(&calm));
    assert_ne!(one(&mut app), second);
    set(&mut app, entity, Some(1), 3);
    let storm = ("0/client/music/storm.mp3".to_owned(), rise, silent);
    assert_eq!(playing(&mut app), from_ref(&storm));
    // Silence, and a piece the file lacks.
    set(&mut app, entity, None, 4);
    assert_eq!(playing(&mut app), []);
    set(&mut app, entity, Some(1), 5);
    assert_eq!(playing(&mut app), [storm]);
    set(&mut app, entity, Some(2), 6);
    assert_eq!(playing(&mut app), []);
    assert_eq!(playing(&mut app), []);
    // A load takes the match's entity away, through which the music plays on, and puts one of a
    // match whose scripts set none yet in its place, which ends it.
    set(&mut app, entity, Some(0), 7);
    assert_eq!(playing(&mut app), from_ref(&calm));
    app.world_mut().despawn(entity);
    assert_eq!(playing(&mut app), [calm]);
    app.world_mut().spawn(MatchCues::default());
    assert_eq!(playing(&mut app), []);
}

#[test]
fn musics_level_rises_and_falls_by_the_shares_of_its_fades() {
    let secs = Duration::from_secs;
    let mut music = PlayingMusic {
        volume: 0.5,
        rise: MusicFade::of(secs(2)),
        fall: None,
    };
    let level = |music: &PlayingMusic, share| music.level(share);
    assert_eq!(level(&music, 1.0), Volume::Linear(0.0));
    // Half its rise of 2 s: 0.5 × 0.5; at a share of a half, half of it.
    music.rise.step(secs(1));
    assert_eq!(level(&music, 1.0), Volume::Linear(0.25));
    assert_eq!(level(&music, 0.5), Volume::Linear(0.125));
    music.rise.step(secs(5));
    assert_eq!(level(&music, 1.0), Volume::Linear(0.5));
    assert_eq!(level(&music, 4.0), Volume::Linear(1.0));
    // A quarter of its fall of 4 s leaves three quarters.
    music.fall = Some(MusicFade::of(secs(4)));
    music.fall.as_mut().unwrap().step(secs(1));
    assert_eq!(level(&music, 1.0), Volume::Linear(0.375));
    // A fade of no length is whole from its start.
    assert_eq!(MusicFade::of(Duration::ZERO).share(), 1.0);
}
