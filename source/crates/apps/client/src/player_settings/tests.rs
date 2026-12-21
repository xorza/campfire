use bevy::math::Vec2;
use campfire_client_files::{CameraFile, CameraHeight, PlayerSetting, SoundVolumes};
use campfire_host::ClientLayout;
use campfire_store::internals::TestDir;

use crate::player_settings;
use crate::player_settings::settings_file::SettingsFile;

#[test]
fn the_settings_read_as_the_options_write_them_and_as_the_mode_s_own_of_no_file_or_a_broken_one() {
    let dir = TestDir::new();
    let data = dir.path("data");
    let layout = ClientLayout::at(data.clone());
    // No directory, no file: the mode's own.
    assert_eq!(player_settings::read(&layout), SettingsFile::default());
    let mut settings = SettingsFile::default();
    settings.set(PlayerSetting::Music, 0.5).unwrap();
    player_settings::write(&data, &settings).unwrap();
    assert_eq!(
        dir.read_text("data/settings.toml"),
        "sounds = 1.0\nspeech = 1.0\nmusic = 0.5\nscroll = 1.0\n\
         relays = [\"wss://relay.damus.io\", \"wss://nos.lol\", \"wss://relay.primal.net\"]\n"
    );
    assert_eq!(player_settings::read(&layout), settings);
    // A file a hand broke, or one past the bound, reads as the mode's own.
    dir.write("data/settings.toml", "music = -1.0\n");
    assert_eq!(player_settings::read(&layout), SettingsFile::default());
    dir.write("data/settings.toml", " ".repeat(4097));
    assert_eq!(player_settings::read(&layout), SettingsFile::default());
}

#[test]
fn the_settings_scale_the_mode_s_own_volumes_and_scroll() {
    let mut settings = SettingsFile::default();
    settings.set(PlayerSetting::Sounds, 1.25).unwrap();
    settings.set(PlayerSetting::Speech, 0.5).unwrap();
    settings.set(PlayerSetting::Music, 0.5).unwrap();
    settings.set(PlayerSetting::Scroll, 2.5).unwrap();
    // 0.8 × 1.25 = 1, 0.75 × 1.25 = 0.9375, 0.7 × 0.5 = 0.35, 0.55 × 0.5 = 0.275.
    let own = SoundVolumes {
        positional: 0.8,
        flat: 0.75,
        speech: 0.7,
        music: 0.55,
    };
    assert_eq!(
        player_settings::volumes(&settings, own),
        SoundVolumes {
            positional: 1.0,
            flat: 0.9375,
            speech: 0.7 * 0.5,
            music: 0.275,
        }
    );
    // The scroll, 200 m/s across and 250 along, takes its share, 500 and 625; nothing else
    // moves.
    let camera = CameraFile {
        pitch: 37.5,
        yaw: 0.0,
        field_of_view: 50.0,
        height: CameraHeight {
            least: 120.0,
            most: 310.0,
        },
        scroll: Vec2::new(200.0, 250.0),
        turn: 3.0,
        drag_turn: 0.01,
        zoom_notch: 10.0,
        zoom_key: 300.0,
        edge: 3.0,
        background: [0, 0, 0],
    };
    assert_eq!(
        player_settings::camera(&settings, camera),
        CameraFile {
            scroll: Vec2::new(500.0, 625.0),
            ..camera
        }
    );
    // The mode's own scale nothing.
    let own_settings = SettingsFile::default();
    assert_eq!(player_settings::volumes(&own_settings, own), own);
    assert_eq!(player_settings::camera(&own_settings, camera), camera);
}
