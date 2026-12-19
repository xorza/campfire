use std::num::{NonZeroU8, NonZeroU16};
use std::sync::Arc;

use bevy::ecs::message::Messages;
use campfire_client_files::HudFile;
use campfire_common::{Tick, Ticks};
use campfire_math::Num;
use campfire_mode::CaptionId;
use campfire_test_packages::{Edit, PackageTree, TestMode};

use super::*;
use crate::test_app;

/// Two lines at most, ten letters a second, each line 500 ms after the block reaches it, the block
/// shown and hidden 200 ms in turn, and a fade of 1 s.
fn look() -> CaptionLook {
    let count = |count| NonZeroU8::new(count).unwrap();
    CaptionLook {
        at: [Num::ZERO, Num::ONE / Num::int(2)],
        points: count(12),
        color: [255, 255, 255, 255],
        lines: count(2),
        letters_per_min: NonZeroU16::new(600).unwrap(),
        delay_ms: 500,
        blink_ms: NonZeroU32::new(200).unwrap(),
        fade_ms: 1000,
    }
}

const fn ms(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

#[test]
fn a_caption_types_a_letter_at_a_time_each_line_after_its_delay_blinks_its_block_and_fades() {
    let caption = TypedCaption::new("AÉ\nxyz\nlost", look(), ms(0), ms(3000));
    // The third line is past the look's two. `AÉ` at 500 and 600 ms; the block reaches the second
    // line at 700, whose letters come at 1200, 1300 and 1400.
    assert_eq!(caption.lines.len(), 2);
    let texts = |age| {
        let typed = |line: &TypedLine| line.typed_text(ms(age), caption.letter).to_owned();
        let texts: Vec<_> = caption.lines.iter().map(typed).collect();
        (
            texts.join("|"),
            caption.typed_at(ms(age)),
            caption.line_at(ms(age)),
        )
    };
    let typed = |text: &str, letters, line| (text.to_owned(), letters, line);
    assert_eq!(texts(0), typed("|", 0, 0));
    assert_eq!(texts(499), typed("|", 0, 0));
    assert_eq!(texts(500), typed("A|", 1, 0));
    assert_eq!(texts(600), typed("AÉ|", 2, 0));
    assert_eq!(texts(699), typed("AÉ|", 2, 0));
    assert_eq!(texts(700), typed("AÉ|", 2, 1));
    assert_eq!(texts(1200), typed("AÉ|x", 3, 1));
    assert_eq!(texts(1400), typed("AÉ|xyz", 5, 1));
    assert_eq!(texts(3000), typed("AÉ|xyz", 5, 1));
    // The block shows for 200 ms of each 400, from the line's start: at 700 it shows again, though
    // 700 is in the caption's fourth 200 ms, a hidden one.
    let block = |age| caption.shows_block(ms(age), look());
    let shows = [0, 199, 200, 399, 400, 699, 700, 899, 900].map(block);
    assert_eq!(
        shows,
        [true, true, false, false, true, false, true, true, false]
    );
    // Whole to 3 s; a quarter gone at half its fade, 1 − 0.5²; none from its end.
    let alpha = |age| caption.alpha(ms(age), look());
    assert_eq!(
        [0, 3000, 3500].map(alpha),
        [Some(1.0), Some(1.0), Some(0.75)]
    );
    assert_eq!(alpha(4000), None);
    // A caption of no line types nothing.
    let empty = TypedCaption::new("", look(), ms(0), ms(1000));
    assert_eq!((empty.line_at(ms(900)), empty.typed_at(ms(900))), (0, 0));
}

#[test]
fn the_matchs_caption_shows_its_modes_text_from_when_the_client_holds_it() {
    let mut tree = PackageTree::of(TestMode::Hooks);
    let data = "modes/hooks/data/mode.toml";
    tree.edit(data, Edit::Set("captions", r#"["mode"]"#));
    let mut app = test_app::view();
    test_app::at_rate(&mut app, 10);
    app.init_resource::<Time<ViewClock>>();
    app.add_plugins(CaptionsPlugin);
    app.insert_resource(ClientPackages::of(&Arc::new(tree.packages())));
    app.insert_resource(MatchHud(HudFile {
        captions: Some(look()),
        ..HudFile::default()
    }));
    app.update();
    let name = {
        let ClientPackages { packages, texts } = app.world().resource::<ClientPackages>();
        let header = &packages.mode().package.header;
        let id = packages.data().captions.first().unwrap();
        texts.text(ShownText::own(header, id))
    };
    let name = name.unwrap();
    // The text each row shows, how many letters' messages the frame wrote, after `passed`.
    let frame = |app: &mut App, passed| {
        let mut clock = app.world_mut().resource_mut::<Time<ViewClock>>();
        clock.advance_by(ms(passed));
        app.update();
        let world = app.world();
        let rows = &world.resource::<ShownCaption>().lines;
        let shown = |row: &CaptionRow| {
            let visible = world.get::<Visibility>(row.text) == Some(&Visibility::Inherited);
            visible.then(|| world.get::<Text>(row.text).unwrap().0.clone())
        };
        let shown: Vec<_> = rows.iter().map(shown).collect();
        let mut typed = app.world_mut().resource_mut::<Messages<CaptionTyped>>();
        (shown, typed.drain().count())
    };
    assert_eq!(frame(&mut app, 0), (vec![None, None], 0));
    // Set at tick 5 of 10 a second, for 20 ticks, 2 s: it types from the frame the client holds it,
    // though its own time is over by then.
    let caption = MatchCaption {
        caption: CaptionId::at(0),
        since: Tick::new(5),
        lasts: Ticks::new(20),
    };
    let joins = |app: &mut App, tick, caption: Option<MatchCaption>| {
        app.insert_resource(SimTick::new(Tick::new(tick)));
        let mut held = app.world_mut().spawn(MatchCues::default());
        if let Some(caption) = caption {
            held.insert(caption);
        }
        held.id()
    };
    let entity = joins(&mut app, 25, None);
    assert_eq!(frame(&mut app, 0), (vec![None, None], 0));
    app.world_mut().entity_mut(entity).insert(caption);
    assert_eq!(frame(&mut app, 0), (vec![Some(String::new()), None], 0));
    let first = name.chars().take(1).collect::<String>();
    assert_eq!(frame(&mut app, 500), (vec![Some(first.clone()), None], 1));
    assert_eq!(frame(&mut app, 50), (vec![Some(first), None], 0));
    // At 2 s it starts to fade, and at 3 s it is gone.
    let (whole, _) = frame(&mut app, 1450);
    assert_eq!(whole, [Some(name), None]);
    assert_eq!(frame(&mut app, 1000), (vec![None, None], 0));
    assert!(app.world().resource::<ShownCaption>().caption.is_none());
    // A client that joins at tick 24 shows it, at 25, its end, not; and a load to a match of none
    // takes it off.
    let shows = |app: &App| app.world().resource::<ShownCaption>().caption.is_some();
    let mut entity = entity;
    let steps = [
        (25, Some(caption), false),
        (24, Some(caption), true),
        (24, None, false),
    ];
    for (tick, caption, held) in steps {
        app.world_mut().despawn(entity);
        entity = joins(&mut app, tick, caption);
        app.update();
        assert_eq!(shows(&app), held, "{tick}: {caption:?}");
    }
}
