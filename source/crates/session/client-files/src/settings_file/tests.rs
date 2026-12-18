use campfire_codec::Toml;

use super::*;

#[test]
fn a_settings_file_gives_its_shares_and_reads_as_it_writes() {
    // The options menu of Zero Hour: the sounds at 100 of 80, the speech at 35 of 70, the music
    // at 100 of 55 halved and the scroll at 125 of 50.
    let mut settings = SettingsFile::default();
    settings.set(PlayerSetting::Sounds, 1.25).unwrap();
    settings.set(PlayerSetting::Speech, 0.5).unwrap();
    settings.set(PlayerSetting::Music, 0.5).unwrap();
    settings.set(PlayerSetting::Scroll, 2.5).unwrap();
    assert_eq!(
        [
            PlayerSetting::Sounds,
            PlayerSetting::Speech,
            PlayerSetting::Music,
            PlayerSetting::Scroll
        ]
        .map(|setting| settings.share(setting)),
        [1.25, 0.5, 0.5, 2.5]
    );
    let text = Toml::write(&settings);
    assert_eq!(
        text,
        "sounds = 1.25\nspeech = 0.5\nmusic = 0.5\nscroll = 2.5\n\
         relays = [\"wss://relay.damus.io\", \"wss://nos.lol\", \"wss://relay.primal.net\"]\n"
    );
    assert_eq!(Toml::parse::<SettingsFile>(&text).unwrap(), settings);
    // A player's own relays, none among them, take the defaults' place, 16 at most.
    let relays = |text: &str| -> Vec<String> {
        let read = Toml::parse::<SettingsFile>(text).unwrap();
        read.relays().iter().map(ToString::to_string).collect()
    };
    assert_eq!(
        relays("relays = [\"ws://127.0.0.1:7000\"]"),
        ["ws://127.0.0.1:7000"]
    );
    assert_eq!(relays("relays = []"), Vec::<String>::new());
    // A relay of no relay's address, 17 relays, or one named twice fails the file.
    let many: Vec<String> = (1..=17)
        .map(|port| format!("\"ws://127.0.0.1:{port}\""))
        .collect();
    for refused in [
        "relays = [\"https://relay.example\"]".to_owned(),
        format!("relays = [{}]", many.join(", ")),
        "relays = [\"wss://nos.lol\", \"wss://nos.lol\"]".to_owned(),
    ] {
        assert!(Toml::parse::<SettingsFile>(&refused).is_err(), "{refused}");
    }
    assert_eq!(
        relays(&format!("relays = [{}]", many[..16].join(", "))).len(),
        16
    );
    // A name, which a file of none lacks, writes after the relays and reads back; one untrimmed
    // reads trimmed, and one of a control character fails the file.
    assert_eq!(settings.name(), None);
    settings.set_name(Some(PlayerName::new("Kassad").unwrap()));
    let text = Toml::write(&settings);
    assert_eq!(
        text,
        "sounds = 1.25\nspeech = 0.5\nmusic = 0.5\nscroll = 2.5\n\
         relays = [\"wss://relay.damus.io\", \"wss://nos.lol\", \"wss://relay.primal.net\"]\n\
         name = \"Kassad\"\n"
    );
    assert_eq!(Toml::parse::<SettingsFile>(&text).unwrap(), settings);
    let read = Toml::parse::<SettingsFile>("name = \" Kassad \"").unwrap();
    assert_eq!(read.name().map(PlayerName::as_str), Some("Kassad"));
    assert!(Toml::parse::<SettingsFile>("name = \"a\\tb\"").is_err());
}

#[test]
fn a_settings_file_takes_the_mode_s_own_of_a_setting_it_lacks_and_refuses_a_share_past_its_bounds()
{
    let mut music = SettingsFile::default();
    music.set(PlayerSetting::Music, 0.0).unwrap();
    assert_eq!(Toml::parse::<SettingsFile>("music = 0.0").unwrap(), music);
    assert_eq!(
        Toml::parse::<SettingsFile>("").unwrap(),
        SettingsFile::default()
    );
    // Below 0, past 10, or no number: refused, and a set leaves the share as it was.
    for share in [-0.5, 10.5, f32::NAN, f32::INFINITY] {
        let mut settings = SettingsFile::default();
        let refused = settings.set(PlayerSetting::Scroll, share).unwrap_err();
        assert!(matches!(
            refused,
            SettingsFileError::Share {
                setting: PlayerSetting::Scroll,
                ..
            }
        ));
        assert_eq!(settings, SettingsFile::default());
    }
    let mut most = SettingsFile::default();
    most.set(PlayerSetting::Sounds, 10.0).unwrap();
    assert_eq!(most.share(PlayerSetting::Sounds), 10.0);
    let refused = Toml::parse::<SettingsFile>("sounds = 11.0").unwrap_err();
    assert!(refused.to_string().contains("sounds"));
    assert!(Toml::parse::<SettingsFile>("gamma = 1.0").is_err());
}
