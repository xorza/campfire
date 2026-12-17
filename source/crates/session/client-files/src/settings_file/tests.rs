use campfire_codec::Toml;

use super::*;

#[test]
fn a_settings_file_gives_its_shares_and_reads_as_it_writes() {
    // The options menu of Zero Hour: the sounds at 100 of 80, the music at
    // 100 of 55 halved and the scroll at 125 of 50.
    let mut settings = SettingsFile::default();
    settings.set(PlayerSetting::Sounds, 1.25).unwrap();
    settings.set(PlayerSetting::Music, 0.5).unwrap();
    settings.set(PlayerSetting::Scroll, 2.5).unwrap();
    assert_eq!(
        [
            PlayerSetting::Sounds,
            PlayerSetting::Music,
            PlayerSetting::Scroll
        ]
        .map(|setting| settings.share(setting)),
        [1.25, 0.5, 2.5]
    );
    let text = Toml::write(&settings);
    assert_eq!(text, "sounds = 1.25\nmusic = 0.5\nscroll = 2.5\n");
    assert_eq!(Toml::parse::<SettingsFile>(&text).unwrap(), settings);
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
