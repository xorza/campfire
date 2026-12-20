use std::cell::RefCell;

use super::*;
use crate::zero_hour::format::mp3::samples::mp3;
use crate::zero_hour::format::wav::samples::wav;
use crate::zero_hour::loss::import_loss::ImportLoss;
use crate::zero_hour::samples::declared;

/// The events and tracks the tests convert: a rifle of three stems and a delay, a voice, an
/// engine of a global range that loops while held, with its start and its stop, a horn of two
/// loops and a delay out of order, a critical siren of a low pass past all, a hum of the world, an
/// event of no file, America's two tracks and the silence, and a dialog of the world.
const AUDIO: &str = "AudioEvent DefaultSoundEffect
  Volume = 100
  PitchShift = -0 0
  Control = random
  Limit = 4
  MinRange = 175
  MaxRange = 800
  Type = ui player
End
AudioEvent RangerWeapon
  Sounds = iranweaa iranweab iranlost
  Control = random interrupt
  PitchShift = -2 2
  VolumeShift = -15
  Limit = 3
  Volume = 60
  Delay = 10 20
  LowPassCutoff = 50
  Type = world shrouded everyone
End
AudioEvent Siren
  Sounds = vengine
  Priority = critical
  LowPassCutoff = 150
  Type = world shrouded everyone
End
AudioEvent RangerVoiceSelect
  Sounds = iransea
  Control = random
  Type = ui voice player
End
AudioEvent Engine
  Sounds = vengine
  Attack = vengstart vengnone
  Decay = vengine
  Control = loop
  Type = world global allies
End
AudioEvent Horn
  Sounds = vengine
  Control = loop
  LoopCount = 2
  Delay = 20 10
End
AudioEvent Silent
  Sounds = gone
End
AudioEvent Hum
  Sounds = vengine
  Type = world everyone
End
MusicTrack Game_USA_01
  Filename = USA_01.mp3
End
MusicTrack Game_USA_02
  Filename = USA_02.mp3
End
MusicTrack Score
  Filename = usa_01.mp3
  Volume = 80
End
MusicTrack Lost
  Filename = lost.mp3
End
MusicTrack Wrong
  Filename = wrong.mp3
End
MusicTrack Game_Silent
  Filename = Silence60.mp3
End
DialogEvent EvaUSA_LowPower
  Filename = EUPower.wav
  Volume = 90
  Type = world everyone
End
";

/// The archives' files: the rifle's first stem in English and in the general folder, its second
/// as IMA ADPCM, the voice and the engine as PCM, the tracks, and the dialog's speech in English.
fn archives() -> BTreeMap<ArchivePath, Vec<u8>> {
    let pcm = wav([1, 1, 2, 16], 22_050, None, &[1, 0, 2, 0]);
    let adpcm = wav([17, 1, 6, 4], 22_050, None, &[100, 0, 0, 0, 0x07, 0x08]);
    [
        ("data\\audio\\sounds\\english\\iranweaa.wav", pcm.clone()),
        (
            "data\\audio\\sounds\\iranweaa.wav",
            b"not this one".to_vec(),
        ),
        ("data\\audio\\sounds\\iranweab.wav", adpcm),
        ("data\\audio\\sounds\\iransea.wav", pcm.clone()),
        ("data\\audio\\sounds\\vengine.wav", pcm.clone()),
        ("data\\audio\\sounds\\vengstart.wav", pcm.clone()),
        ("data\\audio\\tracks\\usa_01.mp3", mp3(100)),
        ("data\\audio\\tracks\\wrong.mp3", b"no MP3".to_vec()),
        ("data\\audio\\tracks\\usa_02.mp3", mp3(50)),
        ("data\\audio\\tracks\\silence60.mp3", mp3(10)),
        ("data\\audio\\speech\\english\\eupower.wav", pcm),
    ]
    .into_iter()
    .map(|(path, bytes)| (ArchivePath::of(path), bytes))
    .collect()
}

#[test]
fn an_event_converts_once_its_files_read_once_its_language_first_and_adpcm_decoded() {
    let mut audio = AudioIni::default();
    audio.read(AUDIO.as_bytes()).unwrap();
    let held = archives();
    let reads = RefCell::new(Vec::new());
    let mut written = BTreeMap::new();
    let read = |path: &ArchivePath| {
        reads.borrow_mut().push(path.as_str().to_owned());
        Ok(held.get(path).cloned())
    };
    let write = |path: &PackagePath, bytes: &[u8]| {
        assert!(
            written.insert(path.clone(), bytes.to_vec()).is_none(),
            "{path}: once"
        );
        Ok(())
    };
    let mut sounds = SoundImport::new(&audio, Some("english"), read, write);
    let mut losses = LossLog::default();
    let name = declared;
    let path = |text: &str| PackagePath::parse(text).unwrap();
    // The rifle: its English first stem, its decoded second, its third of no file counted; its
    // delay of 10 to 20 ms, once; its volume of 60 % losing up to 15 %, 2 % lower to higher, 3 at
    // once, the fourth stopping the oldest, from 175 to 800, for everyone where they see, muffled
    // to half off the screen.
    assert_eq!(
        sounds.event("RangerWeapon", &mut losses).unwrap(),
        Some(name("rangerweapon"))
    );
    assert_eq!(
        sounds.event("RangerWeapon", &mut losses).unwrap(),
        Some(name("rangerweapon"))
    );
    let rifle = &sounds.events()[&name("rangerweapon")];
    assert_eq!(
        *rifle,
        SoundEvent {
            files: vec![
                path("client/sounds/iranweaa.wav"),
                path("client/sounds/iranweab.wav"),
            ],
            attack: Vec::new(),
            decay: Vec::new(),
            delay_ms: [10, 20],
            loops: SoundLoops::ONCE,
            pick: SoundPick::Random,
            volume: 0.6,
            loss: 0.15,
            pitch: [1.0 + -2.0 / 100.0, 1.0 + 2.0 / 100.0],
            limit: Some(SoundLimit {
                count: NonZeroU16::new(3).unwrap(),
                interrupt: true,
            }),
            range: Some(SoundRange {
                full: 175.0,
                silent: 800.0,
            }),
            class: SoundClass::Effect,
            heard_by: Hearers::Everyone,
            cull: SoundCull::FarOrUnseen,
            low_pass: Some(0.5),
        }
    );
    // The voice flat, for its owner; the engine of the global range, for its allies, looping while
    // held, its start the file of its attack that reads, the missing one counted, its stop its own
    // file; the horn's two loops and its delay out of order counted, of none; no event, and an
    // event of no file, none.
    assert_eq!(
        sounds.event("RangerVoiceSelect", &mut losses).unwrap(),
        Some(name("rangervoiceselect"))
    );
    let voice = &sounds.events()[&name("rangervoiceselect")];
    assert_eq!((voice.range, voice.heard_by), (None, Hearers::Owner));
    // No settings read, the engine's global range of 0 to 0 does not hold: it plays flat,
    // counted.
    assert_eq!(
        sounds.event("Engine", &mut losses).unwrap(),
        Some(name("engine"))
    );
    let engine = &sounds.events()[&name("engine")];
    assert_eq!((engine.range, engine.heard_by), (None, Hearers::Allies));
    assert_eq!(engine.loops, SoundLoops::Held);
    assert_eq!(engine.attack, [path("client/sounds/vengstart.wav")]);
    assert_eq!(engine.decay, [path("client/sounds/vengine.wav")]);
    assert_eq!(
        sounds.event("Horn", &mut losses).unwrap(),
        Some(name("horn"))
    );
    let horn = &sounds.events()[&name("horn")];
    assert_eq!(horn.loops, SoundLoops::Times(NonZeroU16::new(2).unwrap()));
    assert_eq!(horn.delay_ms, [0, 0]);
    // The siren, critical, is heard far and under the shroud, and its low pass past all is
    // counted; the hum, not shrouded, is not heard far alone.
    assert_eq!(
        sounds.event("Siren", &mut losses).unwrap(),
        Some(name("siren"))
    );
    let siren = &sounds.events()[&name("siren")];
    assert_eq!((siren.cull, siren.low_pass), (SoundCull::Never, None));
    assert_eq!(sounds.event("Hum", &mut losses).unwrap(), Some(name("hum")));
    assert_eq!(sounds.events()[&name("hum")].cull, SoundCull::Far);
    assert_eq!(sounds.event("Nothing", &mut losses).unwrap(), None);
    assert_eq!(sounds.event("Silent", &mut losses).unwrap(), None);
    // Each file read once, its language's tried first: the rifle's first found in English, its
    // second and the voice's and the engine's in the general folder, the lost and the gone in
    // neither, the second time the rifle is named none.
    let english = |stem: &str| format!("data\\audio\\sounds\\english\\{stem}.wav");
    let general = |stem: &str| format!("data\\audio\\sounds\\{stem}.wav");
    assert_eq!(
        *reads.borrow(),
        [
            english("iranweaa"),
            english("iranweab"),
            general("iranweab"),
            english("iranlost"),
            general("iranlost"),
            english("iransea"),
            general("iransea"),
            english("vengine"),
            general("vengine"),
            english("vengstart"),
            general("vengstart"),
            english("vengnone"),
            general("vengnone"),
            english("gone"),
            general("gone"),
        ]
    );

    // The music: America's tracks in order, the silence after each; a side of no tracks plays
    // none, and a faction of no known side is left out.
    let music = sounds
        .music(
            name("faction"),
            [
                (name("america"), "USA"),
                (name("china"), "China"),
                (name("civilian"), "Civilian"),
            ],
        )
        .unwrap();
    let usa = [
        "client/music/usa_01.mp3",
        "client/music/silence60.mp3",
        "client/music/usa_02.mp3",
        "client/music/silence60.mp3",
    ];
    assert_eq!(
        music,
        Music {
            choice: name("faction"),
            playlists: BTreeMap::from([(name("america"), usa.map(path).to_vec())]),
        }
    );
    drop(sounds);
    // The files written, each once: the rifle's English first stem as it is, its ADPCM second as
    // PCM of its five samples, the voice, the engine and its start, and the three tracks.
    assert_eq!(written.len(), 8);
    let decoded = WavFile::read(&written[&path("client/sounds/iranweab.wav")]).unwrap();
    assert_eq!(decoded.encoding, WavEncoding::Pcm16);
    assert_eq!(
        written[&path("client/sounds/iranweaa.wav")],
        archives()[&ArchivePath::of("data\\audio\\sounds\\english\\iranweaa.wav")]
    );
    assert_eq!(written[&path("client/music/usa_02.mp3")], mp3(50));
    let dropped = |name: &str, cause| ImportLoss::Sound(Dropped::of(name, cause));
    assert_eq!(
        losses.finish(),
        [
            dropped("RangerWeapon", SoundDropCause::NoFile),
            dropped("Engine", SoundDropCause::NoFile),
            dropped("Engine", SoundDropCause::Numbers),
            dropped("Horn", SoundDropCause::Numbers),
            dropped("Siren", SoundDropCause::Numbers),
            dropped("Nothing", SoundDropCause::NoEvent),
            dropped("Silent", SoundDropCause::NoFile),
        ]
    );
}

#[test]
fn voices_take_the_made_units_create_first_and_the_settings_make_the_sound_file() {
    let mut audio = AudioIni::default();
    audio.read(AUDIO.as_bytes()).unwrap();
    audio
        .read_settings(
            b"AudioSettings\n  GlobalMinRange = 5000\n  GlobalMaxRange = 500000\n  \
              Relative2DVolume = -10%\n  DefaultSoundVolume = 80%\n  Default3DSoundVolume = 80%\n  \
              DefaultSpeechVolume = 70%\n  DefaultMusicVolume = 55%\n  MicrophoneDesiredHeightAboveTerrain = 50.0\n  \
              MicrophoneMaxPercentageBetweenGroundAndCamera = 33.3%\n  ZoomMinDistance = 130.0\n  \
              ZoomMaxDistance = 425.0\n  ZoomSoundVolumePercentageAmount = 20%\nEnd\n",
        )
        .unwrap();
    audio
        .read_misc(b"MiscAudio\n  UnitPromoted = RangerVoiceSelect\nEnd\n")
        .unwrap();
    let held = archives();
    let mut losses = LossLog::default();
    let mut sounds = SoundImport::new(
        &audio,
        None,
        |path: &ArchivePath| Ok(held.get(path).cloned()),
        |_: &PackagePath, _: &[u8]| Ok(()),
    );
    let name = declared;
    // The ranger's select voice and its `VoiceCreate`, which comes before its `VoiceCreated`; a
    // voice of no event is none.
    let voices = IniVoices {
        select: Some("RangerVoiceSelect".to_owned()),
        walk: Some("Nothing".to_owned()),
        attack: None,
        created: Some("Engine".to_owned()),
        create: Some("RangerWeapon".to_owned()),
    };
    assert_eq!(
        sounds.voices(&voices, &mut losses).unwrap(),
        UnitVoices {
            select: Some(name("rangervoiceselect")),
            walk: None,
            attack: None,
            created: Some(name("rangerweapon")),
        }
    );
    // The engine of the global range: 5,000 to 500,000, heard however far.
    assert_eq!(
        sounds.event("Engine", &mut losses).unwrap(),
        Some(name("engine"))
    );
    assert_eq!(
        sounds.events()[&name("engine")].range,
        Some(SoundRange {
            full: 5000.0,
            silent: 500_000.0,
        })
    );
    assert_eq!(sounds.events()[&name("engine")].cull, SoundCull::Never);
    // Positional sounds at 80 %, flat ones 10 % under, 0.8 × 0.9, the speech at 70 %, the music at
    // 55 %; the
    // microphone 50 m up or a third of the way; the zoom's boost of 20 % from 425 m to 130; and
    // the rise's event, the misc audio's.
    assert_eq!(
        sounds.sound_file(None, None, &mut losses).unwrap(),
        SoundFile {
            volumes: SoundVolumes {
                positional: 0.8,
                flat: 0.8 * (1.0 + -0.1),
                speech: 0.7,
                music: 0.55,
            },
            listener: Some(Listener {
                height: 50.0,
                share: 33.3 / 100.0,
            }),
            zoom: Some(ZoomBoost {
                near: 130.0,
                far: 425.0,
                boost: 0.2,
            }),
            music: None,
            promoted: Some(name("rangervoiceselect")),
            mode_music: BTreeMap::new(),
            typed: None,
            announcer: None,
        }
    );
}

#[test]
fn a_scripts_music_and_a_captions_letter_join_the_sound_file_and_a_play_is_its_files_long() {
    let mut audio = AudioIni::default();
    audio.read(AUDIO.as_bytes()).unwrap();
    audio
        .read(
            b"AudioEvent MilitarySubtitlesTyping\n  Sounds = click\nEnd\n\
              AudioEvent Whole\n  Attack = start\n  Sounds = body click\n  Decay = stop\nEnd\n",
        )
        .unwrap();
    // At 1000 samples a second, a sample a millisecond: 20, 300, 5 and 40 ms.
    let long = |count: usize| wav([1, 1, 2, 16], 1000, None, &vec![0; count * 2]);
    let mut held = archives();
    for (stem, count) in [("start", 20), ("body", 300), ("click", 5), ("stop", 40)] {
        let path = ArchivePath::of(&format!("data\\audio\\sounds\\{stem}.wav"));
        held.insert(path, long(count));
    }
    let mut written = Vec::new();
    let mut losses = LossLog::default();
    let mut sounds = SoundImport::new(
        &audio,
        None,
        |path: &ArchivePath| Ok(held.get(path).cloned()),
        |path: &PackagePath, _: &[u8]| {
            written.push(path.as_str().to_owned());
            Ok(())
        },
    );
    // The attack, the first file and the decay: 20 + 300 + 40.
    let whole = sounds.event("Whole", &mut losses).unwrap().unwrap();
    assert_eq!(sounds.millis(&whole), 360);
    // A track of 100 frames of 1152 samples at 44.1 kHz, 2612 ms, at its volume of 80 %; a track
    // the playlists read is read once; and one of no block, of no file and of no MP3 are lost.
    let mut music = |name: &str| sounds.mode_music(name, &mut losses).unwrap();
    let made = |name: &str, ms| {
        Some(NamedMusic {
            music: declared(name),
            ms,
        })
    };
    assert_eq!(music("Score"), made("score", 2612));
    assert_eq!(music("Game_USA_01"), made("game_usa_01", 2612));
    for lost in ["Nothing", "Lost", "Wrong"] {
        assert_eq!(music(lost), None);
    }
    let file = sounds.sound_file(None, None, &mut losses).unwrap();
    assert_eq!(file.typed, Some(declared("militarysubtitlestyping")));
    let piece = |volume| ModeMusic {
        file: PackagePath::parse("client/music/usa_01.mp3").unwrap(),
        volume,
    };
    assert_eq!(
        file.mode_music,
        BTreeMap::from([
            (declared("game_usa_01"), piece(0.0)),
            (declared("score"), piece(0.8))
        ])
    );
    drop(sounds);
    assert_eq!(
        written,
        [
            "client/sounds/body.wav",
            "client/sounds/click.wav",
            "client/sounds/start.wav",
            "client/sounds/stop.wav",
            "client/music/usa_01.mp3",
        ]
    );
    let dropped = |name: &str, cause| ImportLoss::Sound(Dropped::of(name, cause));
    assert_eq!(
        losses.finish(),
        [
            dropped("Nothing", SoundDropCause::NoEvent),
            dropped("Lost", SoundDropCause::NoFile),
            dropped("Wrong", SoundDropCause::Encoding),
        ]
    );
}

#[test]
fn an_announcer_tells_evas_messages_in_each_factions_voice_of_its_side() {
    let mut audio = AudioIni::default();
    audio.read(AUDIO.as_bytes()).unwrap();
    // Low power of America's speech and China's nothing; a unit's loss; a base's attack of a side
    // named in capitals; an enemy's nuke launched; a scud storm of no public power ready; a
    // building's loss of no sound; an ally's attack; a nuke detected of priority 0; and a message
    // the engine does not tell.
    let mut eva = EvaIni::default();
    eva.read(
        b"EvaEvent LowPower\n Priority = 2\n TimeBetweenChecksMS = 120000\n \
          SideSounds\n Side = America\n Sounds = EvaUSA_LowPower\n End\n \
          SideSounds\n Side = China\n Sounds = NoSound\n End\nEnd\n\
          EvaEvent UnitLost\n TimeBetweenChecksMS = 15000\n \
          SideSounds\n Side = America\n Sounds = RangerVoiceSelect\n End\nEnd\n\
          EvaEvent BaseUnderAttack\n Priority = 7\n \
          SideSounds\n Side = AMERICA\n Sounds = RangerVoiceSelect\n End\nEnd\n\
          EvaEvent SuperweaponLaunched_Enemy_Nuke\n Priority = 5\n ExpirationTimeMS = -1\n \
          SideSounds\n Side = America\n Sounds = RangerVoiceSelect\n End\nEnd\n\
          EvaEvent SuperweaponReady_Own_ScudStorm\n \
          SideSounds\n Side = America\n Sounds = RangerVoiceSelect\n End\nEnd\n\
          EvaEvent BuildingLost\n \
          SideSounds\n Side = America\n Sounds = NoSound\n End\nEnd\n\
          EvaEvent AllyUnderAttack\n \
          SideSounds\n Side = America\n Sounds = RangerVoiceSelect\n End\nEnd\n\
          EvaEvent SuperweaponDetected_Enemy_Nuke\n Priority = 0\n \
          SideSounds\n Side = America\n Sounds = RangerVoiceSelect\n End\nEnd\n\
          EvaEvent InsufficientFunds\n \
          SideSounds\n Side = America\n Sounds = RangerVoiceSelect\n End\nEnd\n",
    )
    .unwrap();
    let held = archives();
    let mut losses = LossLog::default();
    let mut sounds = SoundImport::new(
        &audio,
        Some("english"),
        |path: &ArchivePath| Ok(held.get(path).cloned()),
        |_: &PackagePath, _: &[u8]| Ok(()),
    );
    let name = declared;
    let tags = || AnnouncedTags {
        victory: name("counts_for_victory"),
        infantry: name("infantry"),
        vehicle: name("vehicle"),
    };
    // America's voice is its side's, China's is none of its side's nothing, and the GLA's none
    // of no side's.
    let of = AnnouncerSources {
        eva: &eva,
        choice: name("faction"),
        factions: vec![
            (name("usa"), "America"),
            (name("china"), "China"),
            (name("gla"), "GLA"),
        ],
        tags: tags(),
        superweapons: BTreeMap::from([(Superweapon::Nuke, vec![name("power_nuke")])]),
    };
    let voice = |sound: &str| BTreeMap::from([(name("usa"), vec![name(sound)])]);
    let told = |when, priority, pause_ms, expiry_ms, sound: &str| Announcement {
        when,
        priority: NonZeroU32::new(priority).unwrap(),
        pause_ms,
        expiry_ms,
        voices: voice(sound),
    };
    assert_eq!(
        sounds.announcer(&of, &mut losses).unwrap(),
        Some(Announcer {
            choice: name("faction"),
            announcements: vec![
                told(
                    AnnounceWhen::PowerShort,
                    2,
                    120_000,
                    Some(5000),
                    "evausa_lowpower"
                ),
                told(
                    AnnounceWhen::Lost {
                        tags: vec![name("infantry"), name("vehicle")],
                    },
                    1,
                    15_000,
                    Some(5000),
                    "rangervoiceselect",
                ),
                told(
                    AnnounceWhen::Attacked {
                        tags: vec![name("counts_for_victory")],
                    },
                    7,
                    30_000,
                    Some(5000),
                    "rangervoiceselect",
                ),
                told(
                    AnnounceWhen::TimerUsed {
                        actions: vec![name("power_nuke")],
                        whose: Whose::Enemy,
                    },
                    5,
                    30_000,
                    None,
                    "rangervoiceselect",
                ),
            ],
        })
    );
    // The dialog is speech of its English file in the speech's folder, at its volume, flat
    // though it names the world.
    let speech = &sounds.events()[&name("evausa_lowpower")];
    assert_eq!(
        (&speech.files, speech.volume, speech.class, speech.range),
        (
            &vec![PackagePath::parse("client/speech/eupower.wav").unwrap()],
            0.9,
            SoundClass::Speech,
            None
        )
    );
    // EVA of no message it tells is no announcer.
    let none = AnnouncerSources {
        eva: &EvaIni::default(),
        superweapons: BTreeMap::new(),
        factions: Vec::new(),
        tags: tags(),
        choice: name("faction"),
    };
    assert_eq!(sounds.announcer(&none, &mut losses).unwrap(), None);
    assert_eq!(losses.finish(), []);
}

#[test]
fn a_units_sounds_take_their_lives_bands_and_its_walk_its_start_before_its_loop() {
    let mut audio = AudioIni::default();
    audio.read(AUDIO.as_bytes()).unwrap();
    let held = archives();
    let mut losses = LossLog::default();
    let mut sounds = SoundImport::new(
        &audio,
        None,
        |path: &ArchivePath| Ok(held.get(path).cloned()),
        |_: &PackagePath, _: &[u8]| Ok(()),
    );
    let name = declared;
    let num = |bits: i64| Num::from_bits(Num::ONE.to_bits() * bits / 4);
    let share = |above: i64, at_most: i64| LifeShare::new(num(above), num(at_most));
    // Damaged at or below half, really at or below a quarter.
    let bands = [share(1, 2).unwrap(), share(0, 1).unwrap()];
    let event = |name: &str| Some(name.to_owned());
    // The ambient's horn when really damaged and, of no damaged one, its engine above; its walk's
    // start of no file when undamaged, which takes no loop, and the damaged loop below; its
    // rubble, its turret and its afterburners.
    let object = IniUnitSounds {
        ambient: [event("Engine"), None, event("Horn")],
        rubble: event("RangerWeapon"),
        move_start: [event("Silent"), None],
        move_loop: [event("Horn"), event("Engine")],
        turret: event("RangerVoiceSelect"),
        afterburner: event("RangerWeapon"),
    };
    let burner = name("afterburner");
    let engines = SoundWhen::Moves {
        still_ms: 250,
        tags: vec![burner.clone()],
    };
    let sources = UnitSoundSources {
        sounds: &object,
        ambient: engines.clone(),
        burns: Some(burner.clone()),
        bands,
        railroad: None,
    };
    let sound = |sound: &str, when: SoundWhen, life: Option<LifeShare>| UnitSound {
        sound: name(sound),
        when,
        life,
    };
    assert_eq!(
        sounds.unit_sounds(sources, &mut losses).unwrap(),
        [
            sound("horn", engines.clone(), share(0, 1)),
            sound("engine", engines, share(1, 4)),
            sound("engine", SoundWhen::Walks, share(0, 1)),
            sound("rangerweapon", SoundWhen::Dead, None),
            sound("rangervoiceselect", SoundWhen::Turns, None),
            sound("rangerweapon", SoundWhen::Tags { tags: vec![burner] }, None),
        ]
    );
    // One ambient over each life is of any life, and afterburners of a unit that burns none go.
    let object = IniUnitSounds {
        ambient: [event("Engine"), None, None],
        afterburner: event("RangerWeapon"),
        ..IniUnitSounds::default()
    };
    let sources = UnitSoundSources {
        sounds: &object,
        ambient: SoundWhen::Lives,
        burns: None,
        bands,
        railroad: None,
    };
    assert_eq!(
        sounds.unit_sounds(sources, &mut losses).unwrap(),
        [sound("engine", SoundWhen::Lives, None)]
    );
    // An engine runs while it drives on, whistles at the 75th frame before the end of its wait of
    // 10 s, 300 frames, 2.5 s, and clicks over its rail's points; a car, of the same module's
    // sounds, clicks alone.
    let mut railroad = IniRailroad {
        locomotive: true,
        wait_ms: 10_000.0,
        running: event("Engine"),
        whistle: event("Horn"),
        clack: event("RangerWeapon"),
        ..IniRailroad::default()
    };
    let none = IniUnitSounds::default();
    let rail = |railroad| UnitSoundSources {
        sounds: &none,
        ambient: SoundWhen::Lives,
        burns: None,
        bands,
        railroad: Some(railroad),
    };
    let departs = SoundWhen::Departs { before_ms: 2500 };
    let engine = railroad.clone();
    assert_eq!(
        sounds.unit_sounds(rail(&engine), &mut losses).unwrap(),
        [
            sound("engine", SoundWhen::Hauls, None),
            sound("horn", departs, None),
            sound("rangerweapon", SoundWhen::PassesPoint, None),
        ]
    );
    railroad.locomotive = false;
    assert_eq!(
        sounds.unit_sounds(rail(&railroad), &mut losses).unwrap(),
        [sound("rangerweapon", SoundWhen::PassesPoint, None)]
    );
}
