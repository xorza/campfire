use campfire_actions::UnitCommand;

use super::*;
use crate::zero_hour::format::csf::string_table::samples::csf;
use crate::zero_hour::format::ini::audio_ini::AudioIni;
use crate::zero_hour::format::mp3::samples::mp3;
use crate::zero_hour::format::wav::samples::wav;
use crate::zero_hour::samples::declared;
use crate::zero_hour::stages::production_import::script_button::{ButtonGives, NamedOrder};
use crate::zero_hour::stages::production_import::script_press::{PressTakes, PressedOrder};
use crate::zero_hour::types::text_pattern::TextPattern;

/// A map's file of `cues` and no script.
fn file(sounds: &[&str], music: &[&str], captions: &[&str]) -> MapScriptsFile<ScriptCues> {
    let names = |names: &[&str]| names.iter().map(|&name| name.to_owned()).collect();
    MapScriptsFile {
        scripts: Vec::new(),
        groups: Vec::new(),
        counters: 0,
        flags: 0,
        names: 0,
        cues: ScriptCues {
            sounds: names(sounds),
            music: names(music),
            captions: names(captions),
            buttons: Vec::new(),
            sciences: Vec::new(),
            presses: Vec::new(),
        },
        teams: Vec::new(),
        regards: Vec::new(),
        lists: Vec::new(),
        camera: None,
        ai: None,
    }
}

#[test]
fn the_maps_cues_are_made_once_a_speech_with_its_subtitle_and_the_rest_are_lost() {
    let mut audio = AudioIni::default();
    audio
        .read(
            b"DialogEvent Brief\n  Filename = Brief.wav\nEnd\n\
              DialogEvent Plain\n  Filename = Brief.wav\nEnd\n\
              MusicTrack Score\n  Filename = score.mp3\nEnd\n",
        )
        .unwrap();
    // 250 samples at 1000 a second, 250 ms; ten frames of 1152 at 44.1 kHz, 261 ms.
    let speech = wav([1, 1, 2, 16], 1000, None, &[0; 500]);
    let files = BTreeMap::from([
        (ArchivePath::of("data\\audio\\speech\\brief.wav"), speech),
        (ArchivePath::of("data\\audio\\tracks\\score.mp3"), mp3(10)),
    ]);
    // The plain speech's subtitle starts with the translators' `*`.
    let strings = StringTable::read(&csf(&[
        ("DIALOGEVENT:BriefSubtitle", &[("Go!", None)]),
        ("DIALOGEVENT:PlainSubtitle", &[("*Go*", None)]),
        ("MAP:Objective Done", &[("Objective\nDone", None)]),
    ]))
    .unwrap();
    let mut sounds = SoundImport::new(
        &audio,
        None,
        |path: &ArchivePath| Ok(files.get(path).cloned()),
        |_: &PackagePath, _: &[u8]| Ok(()),
    );
    let map = |name: &str| MapName::parse(name).unwrap();
    let first = file(
        &["Brief", "Gone"],
        &["Score", "Silence"],
        &["MAP:Objective Done", "MAP:None"],
    );
    let second = file(&["Plain", "Brief"], &[], &["map:objective done"]);
    let maps = BTreeMap::from([(map("a"), first.clone()), (map("b"), second.clone())]);
    let mut losses = LossLog::default();
    let import = CueImport::convert(&maps, &strings, &mut sounds, &mut losses).unwrap();
    let text = |id: &str| TextId::new(id).unwrap();
    let subtitle = text("caption-dialogevent_briefsubtitle");
    let caption = text("caption-map_objective_done");
    let brief = MadeOrLost::Made(NamedSound {
        sound: declared("brief"),
        ms: 250,
        caption: Some(subtitle.clone()),
    });
    let lost = |name: &str| LostName {
        lost: name.to_owned(),
    };
    let shown = MadeOrLost::Made(NamedCaption {
        caption: caption.clone(),
    });
    // The first map's script takes a button, a science of a perk and one of none, and fires a
    // power.
    let mut first = first;
    let tank = ScriptButton {
        object: "Factory".to_owned(),
        button: "Command_Tank".to_owned(),
        place: None,
    };
    first.cues.buttons = vec![tank.clone()];
    first.cues.sciences = ["SCIENCE_Drill", "SCIENCE_Gone"].map(str::to_owned).into();
    let sale = ButtonOrders {
        orders: vec![NamedOrder {
            unit_type: declared("factory"),
            gives: ButtonGives::Command {
                command: UnitCommand::Sell,
            },
            bots: false,
        }],
        replaced: Vec::new(),
    };
    let order = |button: &ScriptButton| {
        assert_eq!(button, &tank);
        sale.clone()
    };
    let perk = |science: &str| (science == "SCIENCE_Drill").then(|| declared("drill"));
    let fired = ScriptPress::Power("Storm".to_owned());
    first.cues.presses = vec![fired.clone()];
    let storm = PressedOrders {
        orders: vec![PressedOrder {
            unit_type: declared("launcher"),
            gives: ButtonGives::Command {
                command: UnitCommand::AttackMove,
            },
            takes: PressTakes::Point,
            power: None,
        }],
    };
    let press = |press: &ScriptPress| {
        assert_eq!(press, &fired);
        storm.clone()
    };
    let named = import.name(first, order, perk, press).cues;
    assert_eq!(named.buttons, std::slice::from_ref(&sale));
    assert_eq!(named.presses, std::slice::from_ref(&storm));
    let drill = declared("drill");
    assert_eq!(
        named.perks,
        [
            MadeOrLost::Made(NamedPerk { perk: drill }),
            MadeOrLost::Lost(lost("SCIENCE_Gone"))
        ]
    );
    assert_eq!(
        named.sounds,
        [brief.clone(), MadeOrLost::Lost(lost("Gone"))]
    );
    let score = NamedMusic {
        music: declared("score"),
        ms: 261,
    };
    assert_eq!(
        named.music,
        [MadeOrLost::Made(score), MadeOrLost::Lost(lost("Silence"))]
    );
    assert_eq!(
        named.captions,
        [shown.clone(), MadeOrLost::Lost(lost("MAP:None"))]
    );
    // The second map's label is the first's in another case.
    let named = import.name(second, order, perk, press).cues;
    let plain = MadeOrLost::Made(NamedSound {
        sound: declared("plain"),
        ms: 250,
        caption: None,
    });
    assert_eq!(named.sounds, [plain, brief]);
    assert_eq!((named.music, named.captions), (Vec::new(), vec![shown]));
    // What the mode declares, with the captions' texts.
    let names = ["brief", "plain"].map(declared);
    assert_eq!(import.sounds(), BTreeSet::from(names));
    assert_eq!(import.music(), BTreeSet::from([declared("score")]));
    assert_eq!(
        import.captions(),
        BTreeSet::from([subtitle.clone(), caption.clone()])
    );
    assert_eq!(
        import.texts,
        ModeTexts::from([
            (subtitle, TextPattern::from("Go!")),
            (caption, TextPattern::from("Objective\nDone")),
        ])
    );
    let losses = losses.finish();
    // The map's name is the loss's own, not a part of its text.
    assert!(losses.contains(&ImportLoss::MapScript {
        map: map("a"),
        dropped: Dropped::of("MAP:None", MapScriptDropCause::NoText),
    }));
    assert_eq!(losses.len(), 3, "{losses:?}");
}
