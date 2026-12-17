use std::cell::RefCell;

use super::*;
use crate::zero_hour::format::wav::samples::wav;
use crate::zero_hour::loss::import_loss::ImportLoss;
use crate::zero_hour::samples::declared;

/// The events and tracks the tests convert: a rifle of three stems and a delay, a voice, an
/// engine of a global range that loops while held, with its start and its stop, a horn of two
/// loops and a delay out of order, a critical siren of a low pass past all, a hum of the world, an
/// event of no file, and America's two tracks and the silence.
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
MusicTrack Game_Silent
  Filename = Silence60.mp3
End
";

/// The archives' files: the rifle's first stem in English and in the general folder, its second
/// as IMA ADPCM, the voice and the engine as PCM, and the tracks.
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
        ("data\\audio\\sounds\\vengstart.wav", pcm),
        ("data\\audio\\tracks\\usa_01.mp3", b"ID3 one".to_vec()),
        ("data\\audio\\tracks\\usa_02.mp3", b"ID3 two".to_vec()),
        ("data\\audio\\tracks\\silence60.mp3", b"ID3 hush".to_vec()),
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
    assert_eq!(written[&path("client/music/usa_02.mp3")], b"ID3 two");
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
              DefaultMusicVolume = 55%\n  MicrophoneDesiredHeightAboveTerrain = 50.0\n  \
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
    // Positional sounds at 80 %, flat ones 10 % under, 0.8 × 0.9, the music at 55 %; the
    // microphone 50 m up or a third of the way; the zoom's boost of 20 % from 425 m to 130; and
    // the rise's event, the misc audio's.
    assert_eq!(
        sounds.sound_file(None, &mut losses).unwrap(),
        SoundFile {
            volumes: SoundVolumes {
                positional: 0.8,
                flat: 0.8 * (1.0 + -0.1),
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
        }
    );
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
    };
    assert_eq!(
        sounds.unit_sounds(sources, &mut losses).unwrap(),
        [sound("engine", SoundWhen::Lives, None)]
    );
}
