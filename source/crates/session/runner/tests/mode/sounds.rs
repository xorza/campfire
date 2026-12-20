use campfire_common::Tick;
use campfire_script::CapabilityRefusal;
use campfire_values::{NameId, Named};

use super::*;

#[test]
fn a_mode_cues_sounds_mixes_them_sets_the_music_and_shows_captions_and_fades() {
    // The mode declares `rain` and `thunder`, in that order, its sounds 0 and 1, the music `dawn`
    // and `dusk`, and its own name as a caption. The test mode runs 10 ticks a second, so a tick is
    // 100 ms.
    let script = r#"
fn take_input(ctx, player, name, value) {
    if value == "storm" {
        ctx.play_sound("thunder");
        ctx.play_sound_at("rain", vector(1, 0, 2));
        ctx.speak("rain");
        ctx.stop_sound("thunder");
        ctx.stop_silenced_sounds();
        ctx.mark_minimap(MinimapMark::Information, vector(3, 0, 4));
    } else if value == "loud" {
        ctx.set_sound_volume("thunder", 2);
        ctx.set_sound_volume("rain", 0);
        ctx.set_volume(MixPart::Speech, num(1) / 2);
        ctx.set_announcer(false);
    } else if value == "own" {
        ctx.reset_sound_volume("thunder");
    } else if value == "owns" {
        ctx.reset_sound_volumes();
    } else if value == "dusk" {
        ctx.play_music("dusk", 150, 0);
    } else if value == "silence" {
        ctx.stop_music(1000);
    } else if value == "caption" {
        ctx.show_caption("mode", 250);
    } else if value == "flash" {
        ctx.fade(FadeBlend::Add, #{ from: 1, to: 0, rise_ms: 150, hold_ms: 0, fall_ms: 100 });
    } else if value == "dark" {
        ctx.fade(FadeBlend::Multiply, #{ from: 0, to: 1, rise_ms: 0, hold_ms: 0, fall_ms: 0 });
    } else if value == "quiet" {
        ctx.set_sound_volume("rain", -1);
    } else if value == "quieter" {
        ctx.set_volume(MixPart::Music, -1);
    } else if value == "sudden" {
        ctx.stop_music(-1);
    } else if value == "wind" {
        // A name the load cannot read, so the call alone refuses it.
        let wind = "wi";
        wind += "nd";
        ctx.play_sound(wind);
    } else if value == "quake" {
        ctx.shake(2);
        ctx.shake(1, vector(5, 0, 6));
        ctx.shake(0);
        ctx.tremble(vector(7, 0, 8), #{ radius: 300, degrees: 2, ms: 150 });
        ctx.tremble(vector(7, 0, 8), #{ radius: 300, degrees: 2, ms: 0 });
        ctx.tremble(vector(7, 0, 8), #{ radius: 0, degrees: 2, ms: 150 });
        ctx.tremble(vector(7, 0, 8), #{ radius: 300, degrees: 0, ms: 150 });
    } else if value == "drawn" {
        ctx.shake(-1);
    } else if value == "wide" {
        ctx.tremble(vector(7, 0, 8), #{ radius: -300, degrees: 2, ms: 150 });
    } else if value == "turned" {
        ctx.tremble(vector(7, 0, 8), #{ radius: 300, degrees: -2, ms: 150 });
    } else if value == "bright" {
        ctx.fade(FadeBlend::Add, #{ from: 2, to: 0, rise_ms: 0, hold_ms: 0, fall_ms: 0 });
    } else if value == "torn" {
        ctx.fade(FadeBlend::Add, #{ from: 1, to: 0, rise_ms: 0 });
    } else if value == "long" {
        ctx.fade(FadeBlend::Add, #{ from: 1, to: 0, rise_ms: 429496729600, hold_ms: 0, fall_ms: 0 });
    }
}
"#;
    let mut tree = mode_packages(&format!("{script}{PICKING}"));
    tree.edit(DATA, Edit::Set("sounds", r#"["thunder", "rain"]"#));
    tree.edit(DATA, Edit::Set("music", r#"["dusk", "dawn"]"#));
    tree.edit(DATA, Edit::Set("captions", r#"["mode"]"#));
    let mut game = started(&tree, ScriptLimits::ROOMY).unwrap();
    let entity = game.match_entity().unwrap();
    let [rain, thunder] = [0, 1].map(ModeSoundId::at);
    let called = |game: &mut World, value| {
        Mode::tick_inputs(game, &[(0, input("probe", value))]);
        Tick::new(game.resource::<SimTick>().start().get() - 1)
    };
    // The match holds its cues from its spawn, none given, and no mix, music, caption or fade
    // before the first its scripts set.
    assert_eq!(game.get::<MatchCues>(entity), Some(&MatchCues::default()));
    assert_eq!(game.get::<MatchMix>(entity), None);
    assert_eq!(game.get::<MatchMusic>(entity), None);
    assert_eq!(game.get::<MatchCaption>(entity), None);
    assert_eq!(game.get::<MatchFade>(entity), None);
    // Each cue, in the call's order.
    let _ = called(&mut game, "storm");
    let ground = |x, z| Vec3::new(Num::int(x), Num::ZERO, Num::int(z));
    let cues = game.get::<MatchCues>(entity).unwrap();
    assert_eq!(
        cues.log()
            .since(0)
            .map(|given| given.value)
            .collect::<Vec<_>>(),
        [
            Cue::Sound {
                sound: thunder,
                at: None
            },
            Cue::Sound {
                sound: rain,
                at: Some(ground(1, 2))
            },
            Cue::Speech(rain),
            Cue::StopSound(thunder),
            Cue::StopSilenced,
            Cue::Mark {
                mark: MinimapMark::Information,
                at: ground(3, 4)
            },
        ]
    );
    // A shake wherever each player looks and one at a place, and a tremor of 150 ms, 2 ticks; one of
    // no strength, time, radius or degrees is none.
    let _ = called(&mut game, "quake");
    let cues = game.get::<MatchCues>(entity).unwrap();
    let quake: Vec<Cue> = cues.log().since(6).map(|given| given.value).collect();
    let shake = |strength, at| Cue::Shake {
        strength: Num::int(strength),
        at,
    };
    assert_eq!(
        quake,
        [
            shake(2, None),
            shake(1, Some(ground(5, 6))),
            Cue::Tremor(CueTremor {
                at: ground(7, 8),
                radius: Num::int(300),
                degrees: Num::int(2),
                lasts: Ticks::new(2),
            }),
        ]
    );
    // A volume of each sound, the speech's and the announcer's silence; then thunder's its event's
    // again; then each sound's, the parts staying.
    let held = |sound, volume| SoundVolume {
        sound,
        volume: Num::int(volume),
    };
    let _ = called(&mut game, "loud");
    let mix = game.get::<MatchMix>(entity).unwrap();
    assert_eq!(mix.sounds(), [held(rain, 0), held(thunder, 2)]);
    let parts = [MixPart::Effects, MixPart::Speech, MixPart::Music].map(|part| mix.part(part));
    assert_eq!(parts, [Num::ONE, Num::ONE / Num::int(2), Num::ONE]);
    assert!(!mix.announces());
    let _ = called(&mut game, "own");
    let mix = game.get::<MatchMix>(entity).unwrap();
    assert_eq!(mix.sounds(), [held(rain, 0)]);
    let _ = called(&mut game, "owns");
    let mix = game.get::<MatchMix>(entity).unwrap().clone();
    assert_eq!(mix.sounds(), []);
    assert_eq!(mix.part(MixPart::Speech), Num::ONE / Num::int(2));
    // The second piece, at once, what played before it falling 150 ms, 2 ticks; then silence over
    // 1 s, 10 ticks.
    let since = called(&mut game, "dusk");
    let dusk = MatchMusic {
        music: Some(ModeMusicId::at(1)),
        since,
        rise: Ticks::ZERO,
        fall: Ticks::new(2),
    };
    assert_eq!(game.get::<MatchMusic>(entity), Some(&dusk));
    let since = called(&mut game, "silence");
    let silence = MatchMusic {
        music: None,
        since,
        rise: Ticks::ZERO,
        fall: Ticks::new(10),
    };
    assert_eq!(game.get::<MatchMusic>(entity), Some(&silence));
    // A caption of 250 ms, 3 ticks.
    let since = called(&mut game, "caption");
    let caption = MatchCaption {
        caption: CaptionId::at(0),
        since,
        lasts: Ticks::new(3),
    };
    assert_eq!(game.get::<MatchCaption>(entity), Some(&caption));
    // A flash from 1 to 0, of a rise of 150 ms, 2 ticks, no hold, and a fall of 100 ms, 1 tick,
    // from the call's tick.
    let start = called(&mut game, "flash");
    let flash = MatchFade {
        blend: FadeBlend::Add,
        from: Num::ONE,
        to: Num::ZERO,
        rise: 2,
        hold: 0,
        fall: 1,
        start,
    };
    assert_eq!(game.get::<MatchFade>(entity), Some(&flash));
    // A fade replaces the one before it.
    let start = called(&mut game, "dark");
    let dark = MatchFade {
        blend: FadeBlend::Multiply,
        from: Num::ZERO,
        to: Num::ONE,
        rise: 0,
        hold: 0,
        fall: 0,
        start,
    };
    assert_eq!(game.get::<MatchFade>(entity), Some(&dark));
    // A volume below 0, of a sound or a part, a fade of the music's below 0, a sound the mode does
    // not declare, a level past 1, a table short of a phase, a phase past `u32::MAX` ticks, a shake
    // below 0, and a tremor of a radius or of degrees below 0 fail, and change nothing.
    let probes = [
        "quiet", "quieter", "sudden", "wind", "bright", "torn", "long", "drawn", "wide", "turned",
    ];
    Mode::tick_inputs(&mut game, &probes.map(|value| (0, input("probe", value))));
    let refused = [
        FailureKind::Api(ModeRefusal::NegativeVolume.refused()),
        FailureKind::Api(ModeRefusal::NegativeVolume.refused()),
        FailureKind::Api(ModeRefusal::NegativeFade.refused()),
        FailureKind::Api(ApiError::Unknown(ModeSoundId::NAMES)),
        FailureKind::Api(ModeRefusal::NotAFade.refused()),
        FailureKind::Api(ModeRefusal::NotAFade.refused()),
        FailureKind::Api(ModeRefusal::NotAFade.refused()),
        FailureKind::Api(ModeRefusal::NoShake.refused()),
        FailureKind::Api(ModeRefusal::NotATremor.refused()),
        FailureKind::Api(ModeRefusal::NotATremor.refused()),
    ];
    assert_eq!(Mode::failures(&mut game), refused);
    assert_eq!(game.get::<MatchFade>(entity), Some(&dark));
    assert_eq!(game.get::<MatchMix>(entity), Some(&mix));
    assert_eq!(game.get::<MatchMusic>(entity), Some(&silence));
    assert_eq!(game.get::<MatchCues>(entity).unwrap().log().given(), 9);
}
