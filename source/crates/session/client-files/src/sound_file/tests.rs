use std::num::NonZeroU32;

use campfire_codec::Toml;

use crate::announcer::{AnnounceWhen, Announcement, Whose};

use super::*;

#[test]
fn a_sound_file_gives_its_volumes_listener_zoom_playlists_and_announcer_and_refuses_what_does_not_hold()
 {
    // Zero Hour's: positional sounds at 80 %, flat at 72 %, speech at 70 %, music at 55 %; the
    // listener 50 m above the ground or a third of the way to the camera; a near camera raising
    // positional sounds by 20 % from 425 m to 130; America's playlist of a track and the silence
    // after it; the sound a unit's rise plays; and an announcer by the faction of low power, its
    // priority 2, 2 minutes apart, waiting 5 s at most, in America's voice, and of an enemy's
    // nuke ready, waiting for good, in China's.
    let text = r#"
        volumes = { positional = 0.8, flat = 0.72, speech = 0.7, music = 0.55 }
        listener = { height = 50.0, share = 0.333 }
        zoom = { near = 130.0, far = 425.0, boost = 0.2 }

        promoted = "unitpromoted"
        typed = "click"
        mode_music = { end_usa = { file = "client/music/end_usa.mp3", volume = 0.75 } }
        [music]
        choice = "faction"
        playlists = { america = ["client/music/usa_01.mp3", "client/music/silence60.mp3"] }

        [announcer]
        choice = "faction"

        [[announcer.announcements]]
        when = "power_short"
        priority = 2
        pause_ms = 120000
        expiry_ms = 5000
        voices = { america = ["evausa_lowpower"] }

        [[announcer.announcements]]
        when = { timer_ready = { actions = ["power_nuke"], whose = "enemy" } }
        priority = 4
        pause_ms = 30000
        voices = { china = ["evachina_nuke", "evachina_nuke2"] }
    "#;
    let file = Toml::parse::<SoundFile>(text).unwrap();
    let name = |text: &str| DeclaredName::new(text).unwrap();
    let path = |text: &str| PackagePath::parse(text).unwrap();
    assert_eq!(
        file,
        SoundFile {
            volumes: SoundVolumes {
                positional: 0.8,
                flat: 0.72,
                speech: 0.7,
                music: 0.55,
            },
            listener: Some(Listener {
                height: 50.0,
                share: 0.333,
            }),
            zoom: Some(ZoomBoost {
                near: 130.0,
                far: 425.0,
                boost: 0.2,
            }),
            music: Some(Music {
                choice: name("faction"),
                playlists: BTreeMap::from([(
                    name("america"),
                    vec![
                        path("client/music/usa_01.mp3"),
                        path("client/music/silence60.mp3"),
                    ],
                )]),
            }),
            promoted: Some(name("unitpromoted")),
            mode_music: BTreeMap::from([(
                name("end_usa"),
                ModeMusic {
                    file: path("client/music/end_usa.mp3"),
                    volume: 0.75,
                }
            )]),
            typed: Some(name("click")),
            announcer: Some(Announcer {
                choice: name("faction"),
                announcements: vec![
                    Announcement {
                        when: AnnounceWhen::PowerShort,
                        priority: NonZeroU32::new(2).unwrap(),
                        pause_ms: 120_000,
                        expiry_ms: Some(5000),
                        voices: BTreeMap::from([(name("america"), vec![name("evausa_lowpower")])]),
                    },
                    Announcement {
                        when: AnnounceWhen::TimerReady {
                            actions: vec![name("power_nuke")],
                            whose: Whose::Enemy,
                        },
                        priority: NonZeroU32::new(4).unwrap(),
                        pause_ms: 30_000,
                        expiry_ms: None,
                        voices: BTreeMap::from([(
                            name("china"),
                            vec![name("evachina_nuke"), name("evachina_nuke2")]
                        )]),
                    },
                ],
            }),
        }
    );
    assert_eq!(SoundFile::decode(&file.encode()).unwrap(), file);
    // An empty file plays each class whole, at the camera, with no boost, no music and no rise.
    let empty = Toml::parse::<SoundFile>("").unwrap();
    assert_eq!(empty, SoundFile::default());
    assert_eq!(empty.volumes.positional, 1.0);

    // A volume past 1, a listener's share past 1 or a height below 0, a zoom whose far is not
    // past its near, a playlist of no track, music of a volume past 1, an announcement of a test of no action, of a voice
    // of no sound or of priority 0, and 65 announcements are refused.
    let refused = |from: &str, to: &str| {
        let text = text.replacen(from, to, 1);
        Toml::parse::<SoundFile>(&text).unwrap_err().to_string()
    };
    assert!(refused("music = 0.55", "music = 1.2").contains("volume"));
    assert!(refused("share = 0.333", "share = 1.5").contains("listener"));
    assert!(refused("height = 50.0", "height = -1.0").contains("listener"));
    assert!(refused("far = 425.0", "far = 130.0").contains("zoom"));
    let silent = refused(
        "[\"client/music/usa_01.mp3\", \"client/music/silence60.mp3\"]",
        "[]",
    );
    assert!(silent.contains("`america`"), "{silent}");
    let loud = refused("volume = 0.75", "volume = 1.5");
    assert!(loud.contains("`end_usa`"), "{loud}");
    assert!(refused("speech = 0.7", "speech = 1.5").contains("volume"));
    assert!(refused("[\"power_nuke\"]", "[]").contains("announcement at 1 tests nothing"));
    let voiceless = refused("[\"evausa_lowpower\"]", "[]");
    assert!(voiceless.contains("announcement at 0 gives"), "{voiceless}");
    assert!(Toml::parse::<SoundFile>(&text.replacen("priority = 2", "priority = 0", 1)).is_err());
    let mut many = Toml::parse::<SoundFile>(text).unwrap();
    let announcer = many.announcer.as_mut().unwrap();
    let first = announcer.announcements[0].clone();
    announcer
        .announcements
        .resize(Announcer::MOST, first.clone());
    assert_eq!(many.check(), Ok(()));
    many.announcer.as_mut().unwrap().announcements.push(first);
    assert_eq!(many.check(), Err(SoundFileError::Announcements(65)));
}
