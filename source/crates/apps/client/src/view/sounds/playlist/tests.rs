use bevy::asset::AssetApp;

use super::*;
use crate::test_app;

#[test]
fn a_track_is_asked_for_at_its_first_play_and_kept() {
    let mut app = test_app::assets();
    app.init_asset::<AudioSource>();
    let assets = app.world().resource::<AssetServer>().clone();
    let paths = ["a", "b"].map(|name| {
        let path = format!("client/music/{name}.mp3");
        PackagePath::parse(&path).unwrap()
    });
    let mut playlist = Playlist::of(&paths);
    let asked = |playlist: &Playlist| {
        playlist
            .tracks
            .iter()
            .map(AudioLoad::is_asked)
            .collect::<Vec<_>>()
    };
    assert_eq!(asked(&playlist), [false, false]);
    // Its first track plays first: that one alone is asked for.
    let first = playlist.next(&assets).unwrap();
    assert_eq!(asked(&playlist), [true, false]);
    let path = first.path().unwrap().to_string();
    assert_eq!(path, "package://0/client/music/a.mp3");
    // Its second after it, then its first again, of the same handle.
    assert_ne!(playlist.next(&assets).unwrap(), first);
    assert_eq!(asked(&playlist), [true, true]);
    assert_eq!(playlist.next(&assets).unwrap(), first);
    assert_eq!(Playlist::of(&[]).next(&assets), None);
}
