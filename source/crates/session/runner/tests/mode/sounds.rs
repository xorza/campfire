use campfire_common::Tick;
use campfire_script::CapabilityRefusal;
use campfire_values::{NameId, Named};

use super::*;

#[test]
fn a_mode_plays_its_sounds_sets_their_volumes_and_fades_every_view() {
    // The mode declares `rain` and `thunder`, in that order, its sounds 0 and 1. The test mode
    // runs 10 ticks a second, so a tick is 100 ms.
    let script = r#"
fn take_input(ctx, player, name, value) {
    if value == "storm" {
        ctx.play_sound("thunder");
        ctx.play_sound("rain");
    } else if value == "loud" {
        ctx.set_sound_volume("thunder", 2);
    } else if value == "flash" {
        ctx.fade(FadeBlend::Add, #{ from: 1, to: 0, rise_ms: 150, hold_ms: 0, fall_ms: 100 });
    } else if value == "dark" {
        ctx.fade(FadeBlend::Multiply, #{ from: 0, to: 1, rise_ms: 0, hold_ms: 0, fall_ms: 0 });
    } else if value == "quiet" {
        ctx.set_sound_volume("rain", -1);
    } else if value == "wind" {
        // A name the load cannot read, so the call alone refuses it.
        let wind = "wi";
        wind += "nd";
        ctx.play_sound(wind);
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
    let mut game = started(&tree, ScriptLimits::ROOMY).unwrap();
    let entity = game.match_entity().unwrap();
    let [rain, thunder] = [0, 1].map(ModeSoundId::at);
    // The match of a mode of sounds holds them from its spawn, none played, each at its event's
    // volume, and no fade before its first.
    let sounds = game.get::<ModeSounds>(entity).unwrap();
    assert_eq!((sounds.played(), sounds.volumes()), (0, &[None, None][..]));
    assert_eq!(game.get::<MatchFade>(entity), None);
    // Two plays, in the call's order; then a volume of thunder's, 2, its rain's its event's own.
    Mode::tick_inputs(&mut game, &[(0, input("probe", "storm"))]);
    let sounds = game.get::<ModeSounds>(entity).unwrap();
    assert_eq!(sounds.played(), 2);
    assert_eq!(sounds.since(0).collect::<Vec<_>>(), [thunder, rain]);
    assert_eq!(sounds.volumes(), [None, None]);
    Mode::tick_inputs(&mut game, &[(0, input("probe", "loud"))]);
    let sounds = game.get::<ModeSounds>(entity).unwrap();
    assert_eq!(sounds.volumes(), [None, Some(Num::int(2))]);
    assert_eq!(sounds.played(), 2);
    // A flash from 1 to 0, of a rise of 150 ms, 2 ticks, no hold, and a fall of 100 ms, 1 tick,
    // from the call's tick.
    Mode::tick_inputs(&mut game, &[(0, input("probe", "flash"))]);
    let start = Tick::new(game.resource::<SimTick>().start().get() - 1);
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
    Mode::tick_inputs(&mut game, &[(0, input("probe", "dark"))]);
    let dark = MatchFade {
        blend: FadeBlend::Multiply,
        from: Num::ZERO,
        to: Num::ONE,
        rise: 0,
        hold: 0,
        fall: 0,
        start: start.after(Ticks::new(1)),
    };
    assert_eq!(game.get::<MatchFade>(entity), Some(&dark));
    // A volume below 0, a sound the mode does not declare, a level past 1, a table short of a
    // phase, and a phase past `u32::MAX` ticks fail, and change nothing.
    let probes =
        ["quiet", "wind", "bright", "torn", "long"].map(|value| (0, input("probe", value)));
    Mode::tick_inputs(&mut game, &probes);
    let refused = [
        FailureKind::Api(ModeRefusal::NegativeVolume.refused()),
        FailureKind::Api(ApiError::Unknown(ModeSoundId::NAMES)),
        FailureKind::Api(ModeRefusal::NotAFade.refused()),
        FailureKind::Api(ModeRefusal::NotAFade.refused()),
        FailureKind::Api(ModeRefusal::NotAFade.refused()),
    ];
    assert_eq!(Mode::failures(&mut game), refused);
    assert_eq!(game.get::<MatchFade>(entity), Some(&dark));
    let sounds = game.get::<ModeSounds>(entity).unwrap();
    assert_eq!(sounds.played(), 2);
    assert_eq!(sounds.volumes(), [None, Some(Num::int(2))]);
}
