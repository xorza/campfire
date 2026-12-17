use std::num::NonZeroU32;

use bevy::app::App;
use bevy::asset::Handle;
use campfire_client_files::Minimap;
use campfire_common::PlayerSlot;
use campfire_sim::IdAllocator;

use super::*;
use crate::test_app;
use crate::view::minimap::{Frame, Radar, fill};

/// A mark of one color, red, and no quiet, which lives 1 s, fades over its last 0.5 s, stands 4
/// cells from its event, never shrinking, and turns once a second.
fn red() -> AttackMark {
    let ms = |ms| NonZeroU32::new(ms).unwrap();
    AttackMark {
        colors: [[255, 0, 0, 255]; 2],
        life_ms: 1000,
        fade_ms: 500,
        radius: [4, 4],
        shrink_ms: ms(1000),
        turn_ms: ms(1000),
        quiet_ms: 0,
    }
}

/// At 30 ticks a second.
fn rate() -> MatchRate {
    MatchRate::new(NonZeroU32::new(30).unwrap())
}

/// A minimap of 16 cells over x and z 0 to 160: cells of 10 m.
fn ground() -> MinimapGround {
    MinimapGround {
        side: 16,
        frame: Frame {
            corner: Vec2::ZERO,
            size: Vec2::splat(160.0),
        },
        colors: vec![[0; 3]; 16 * 16],
    }
}

/// The events of `mark`, one at the minimap's centre, (80, 80), at tick 0.
fn centred(mark: AttackMark) -> RadarEvents {
    let mut events = RadarEvents::new(Some(mark));
    events.push(RadarEvent {
        at: Vec2::splat(80.0),
        tick: Tick::new(0),
    });
    events
}

/// The texels of `events` drawn at `tick` on a black minimap of `ground()`.
fn drawn(events: &RadarEvents, tick: u64) -> Vec<u8> {
    let mut texels = vec![0; 16 * 16 * 4];
    let time = EventTime {
        now: Tick::new(tick),
        rate: rate(),
    };
    events.draw(&mut texels, &ground(), time);
    texels
}

/// The color of the cell at column `x` and row `y` of `texels`.
fn at(texels: &[u8], [x, y]: [usize; 2]) -> [u8; 3] {
    let at = (y * 16 + x) * 4;
    [texels[at], texels[at + 1], texels[at + 2]]
}

#[test]
fn a_mark_is_a_triangle_round_its_event_that_turns_shrinks_and_fades() {
    // At tick 0 the corners stand 40 m from (80, 80) at 0 and ∓120°: (120, 80), and (60, 80 ∓
    // 34.64), the cells (12, 8), (6, 4) and (6, 11). Its sides are the lines between them, and
    // nothing else is drawn, its centre neither.
    let events = centred(red());
    let texels = drawn(&events, 0);
    let mut sides = vec![0; 16 * 16 * 4];
    for (from, to) in [([12, 8], [6, 4]), ([6, 4], [6, 11]), ([6, 11], [12, 8])] {
        line(&mut sides, 16, from, to, fill([255, 0, 0]));
    }
    let lit =
        |texels: &[u8]| -> Vec<usize> { (0..256).filter(|&cell| texels[cell * 4] != 0).collect() };
    assert_eq!(lit(&texels), lit(&sides));
    assert_eq!(at(&texels, [8, 8]), [0; 3]);
    // A quarter turn later, at 250 ms, tick 7.5: at tick 8, 266.7 ms, the first corner has turned
    // clockwise past straight down, 96°: (80 − 4.18, 80 + 39.78), the cell (7, 11).
    let turned = drawn(&events, 8);
    assert_eq!(at(&turned, [7, 11]), [255, 0, 0]);
    assert_eq!(at(&turned, [12, 8]), [0; 3]);
    // Past its first 0.5 s it fades. A mark of no radius draws its three sides on its event's
    // cell: whole at tick 0, 255; at tick 24, 800 ms, 0.2 s before its end, each laid at 0.2 / 0.5
    // of its alpha over the last, 0 → 102 → 163.2 → 199.8, rounded at each: 102, 163, 200. At
    // its end, tick 30, nothing is drawn.
    let point = centred(AttackMark {
        radius: [0, 0],
        ..red()
    });
    assert_eq!(at(&drawn(&point, 0), [8, 8]), [255, 0, 0]);
    let fading = drawn(&point, 24);
    assert_eq!(at(&fading, [8, 8]), [200, 0, 0]);
    assert_eq!(lit(&fading), [8 * 16 + 8]);
    assert_eq!(drawn(&events, 30), vec![0; 16 * 16 * 4]);
    // A mark from 8 cells, which would shrink to nothing in 1 s, to 2 at the least: at tick 15,
    // 0.5 s, it stands 4 cells away, at (120, 80); at tick 27, 0.9 s, 2, at (100, 80).
    let shrinking = centred(AttackMark {
        radius: [8, 2],
        turn_ms: NonZeroU32::new(1_000_000_000).unwrap(),
        fade_ms: 0,
        ..red()
    });
    assert_eq!(at(&drawn(&shrinking, 15), [12, 8]), [255, 0, 0]);
    assert_eq!(at(&drawn(&shrinking, 27), [10, 8]), [255, 0, 0]);
    // A side shades from its first color to its second, red to blue; each corner takes the
    // color of the side drawn last through it: the first corner ends the last side, blue, the
    // second and the third start the second and the last, red.
    let shaded = centred(AttackMark {
        colors: [[255, 0, 0, 255], [0, 0, 255, 255]],
        ..red()
    });
    let texels = drawn(&shaded, 0);
    assert_eq!(at(&texels, [12, 8]), [0, 0, 255]);
    assert_eq!(at(&texels, [6, 4]), [255, 0, 0]);
    assert_eq!(at(&texels, [6, 11]), [255, 0, 0]);
    // It shows while it lives, and none shows of no mark.
    let time = |tick| EventTime {
        now: Tick::new(tick),
        rate: rate(),
    };
    assert!(events.shows(time(29)));
    assert!(!events.shows(time(30)));
    let mut none = RadarEvents::new(None);
    none.push(RadarEvent {
        at: Vec2::ZERO,
        tick: Tick::new(0),
    });
    assert!(!none.shows(time(0)));
    assert_eq!(drawn(&none, 0), vec![0; 16 * 16 * 4]);
}

#[test]
fn the_events_keep_the_newest_64_and_the_last_s_place() {
    // 65 events, the n-th at (n, 0) and tick n: the 65th replaces the first.
    let mut events = RadarEvents::new(Some(red()));
    for n in 0..65_u16 {
        events.push(RadarEvent {
            at: Vec2::new(f32::from(n), 0.0),
            tick: Tick::new(u64::from(n)),
        });
    }
    assert_eq!(events.events.len(), 64);
    assert_eq!(events.events[0].at, Vec2::new(64.0, 0.0));
    assert_eq!(events.events[1].at, Vec2::new(1.0, 0.0));
    assert_eq!(events.last, Some(Vec2::new(64.0, 0.0)));
    // At tick 70, the last of tick 64 is 6 ticks old: quiet for 7 ticks, not for 6; one of a
    // tick to come, as a rollback leaves it, is quiet.
    assert!(events.is_quiet(Tick::new(70), Ticks::new(7)));
    assert!(!events.is_quiet(Tick::new(70), Ticks::new(6)));
    assert!(events.is_quiet(Tick::new(10), Ticks::new(1)));
}

#[test]
fn a_drop_of_the_player_s_unit_s_life_marks_an_attack_after_the_quiet() {
    // The client plays player slot 1. A mark of a quiet of 1 s, 30 ticks; type 1 is never on
    // the minimap.
    let mut app = test_app::view();
    test_app::play(&mut app);
    app.insert_resource(rate());
    app.insert_resource(MinimapView {
        look: Minimap::default(),
        image: Handle::default(),
        radar: Radar::None,
        fog_cells: Vec::new(),
        shown: vec![RadarShown::Everyone, RadarShown::Never],
    });
    let quiet = AttackMark {
        quiet_ms: 1000,
        ..red()
    };
    app.insert_resource(RadarEvents::new(Some(quiet)));
    let life = |life| Life::full(Num::int(life));
    let mut ids = IdAllocator::default();
    let mut unit = |app: &mut App, player_slot, unit_type, at: (i32, i32, i32)| {
        let owner = Owner::new(PlayerSlot::new(player_slot));
        let parts = (ids.allocate(), owner, UnitType::new(unit_type));
        let place = Position::from(at);
        app.world_mut().spawn((parts, place, life(100))).id()
    };
    let mine = unit(&mut app, 1, 0, (3, 0, -2));
    let theirs = unit(&mut app, 0, 0, (5, 0, 5));
    let hidden = unit(&mut app, 1, 1, (7, 0, 7));
    let hear = |app: &mut App| {
        app.world_mut()
            .run_system_cached(RadarEvents::hear)
            .unwrap();
        let events = app.world().resource::<RadarEvents>();
        (events.events.len(), events.last)
    };
    // The first frame hears the player's units' lives and marks nothing.
    assert_eq!(hear(&mut app), (0, None));
    assert!(app.world().get::<LifeHeard>(mine).is_some());
    assert!(app.world().get::<LifeHeard>(theirs).is_none());
    // A drop of another player's unit, or of the player's of a type the minimap never shows,
    // marks nothing; a drop of the player's marks its place.
    for drop in [theirs, hidden] {
        app.world_mut().entity_mut(drop).insert(life(50));
    }
    assert_eq!(hear(&mut app), (0, None));
    app.world_mut().entity_mut(mine).insert(life(90));
    let first = Some(Vec2::new(3.0, -2.0));
    assert_eq!(hear(&mut app), (1, first));
    // Within the quiet, at tick 29, a drop marks nothing, nor does a rise; at tick 30 a drop of
    // the unit moved to (9, 0, 9) marks there.
    app.insert_resource(SimTick::new(Tick::new(29)));
    app.world_mut().entity_mut(mine).insert(life(80));
    assert_eq!(hear(&mut app), (1, first));
    app.insert_resource(SimTick::new(Tick::new(30)));
    app.world_mut().entity_mut(mine).insert(life(95));
    assert_eq!(hear(&mut app), (1, first));
    let moved = Position::from((9, 0, 9));
    app.world_mut().entity_mut(mine).insert((moved, life(70)));
    assert_eq!(hear(&mut app), (2, Some(Vec2::splat(9.0))));
    // A unit that becomes the player's hears its life from then on: its first drop marks.
    app.insert_resource(SimTick::new(Tick::new(60)));
    let taken = Owner::new(PlayerSlot::new(1));
    app.world_mut().entity_mut(theirs).insert(taken);
    assert_eq!(hear(&mut app), (2, Some(Vec2::splat(9.0))));
    app.world_mut().entity_mut(theirs).insert(life(40));
    assert_eq!(hear(&mut app), (3, Some(Vec2::splat(5.0))));
}
