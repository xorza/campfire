use std::num::NonZeroU32;

use bevy::app::{App, Update};
use bevy::asset::Handle;
use bevy::ecs::message::Messages;
use campfire_common::PlayerSlot;
use campfire_math::Vec3;
use campfire_mode::MatchCues;
use campfire_sim::IdAllocator;

use super::*;
use crate::test_app;
use crate::view::minimap::tests::fill;
use crate::view::minimap::{Frame, Radar};

/// A mark of one color, red, which lives 1 s, fades over its last 0.5 s, stands 4 cells from its
/// event, never shrinking, and turns clockwise once a second.
fn red() -> RadarMark {
    let ms = |ms| NonZeroU32::new(ms).unwrap();
    RadarMark {
        colors: [[255, 0, 0, 255]; 2],
        life_ms: 1000,
        fade_ms: 500,
        radius: [4, 4],
        shrink_ms: ms(1000),
        turn_ms: ms(1000),
        spin: RadarSpin::Clockwise,
    }
}

/// The events of a minimap that marks an attack by `mark`, after `quiet_ms`.
fn attacks(mark: RadarMark, quiet_ms: u32) -> RadarEvents {
    RadarEvents::new(&Minimap {
        attack: Some(AttackMark { mark, quiet_ms }),
        ..Minimap::default()
    })
}

/// An attack's event at `at`, at tick `tick`.
const fn attack(at: Vec2, tick: u64) -> RadarEvent {
    RadarEvent {
        at,
        tick: Tick::new(tick),
        kind: EventKind::Attack,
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

/// The events of an attack's `mark`, one at the minimap's centre, (80, 80), at tick 0.
fn centred(mark: RadarMark) -> RadarEvents {
    let mut events = attacks(mark, 0);
    events.push(attack(Vec2::splat(80.0), 0));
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
    let point = centred(RadarMark {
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
    let shrinking = centred(RadarMark {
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
    let shaded = centred(RadarMark {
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
    let mut none = RadarEvents::new(&Minimap::default());
    none.push(attack(Vec2::ZERO, 0));
    assert!(!none.shows(time(0)));
    assert_eq!(drawn(&none, 0), vec![0; 16 * 16 * 4]);
}

#[test]
fn the_events_keep_the_newest_64_and_the_last_s_place() {
    // 65 events, the n-th at (n, 0) and tick n: the 65th replaces the first.
    let mut events = attacks(red(), 0);
    for n in 0..65_u16 {
        events.push(attack(Vec2::new(f32::from(n), 0.0), u64::from(n)));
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
    // A beacon's event, at tick 70, is the last, and no attack's quiet: at tick 71 the attack of
    // tick 64 is 7 ticks old.
    events.push(RadarEvent {
        at: Vec2::new(5.0, 5.0),
        tick: Tick::new(70),
        kind: EventKind::Information,
    });
    assert_eq!(events.last, Some(Vec2::new(5.0, 5.0)));
    assert!(!events.is_quiet(Tick::new(71), Ticks::new(7)));
}

#[test]
fn a_drop_of_the_player_s_unit_s_life_marks_an_attack_after_the_quiet() {
    // The client plays player slot 1. A mark of a quiet of 1 s, 30 ticks; type 1 is never on
    // the minimap. Each mark tells its unit.
    let mut app = test_app::view();
    app.add_message::<AttackMarked>();
    test_app::play(&mut app);
    app.insert_resource(rate());
    app.insert_resource(MinimapView {
        look: Minimap::default(),
        ground: Handle::default(),
        overlay: Handle::default(),
        material: Handle::default(),
        radar: Radar::None,
        fog_cells: Vec::new(),
        shown: vec![RadarShown::Everyone, RadarShown::Never],
    });
    app.insert_resource(attacks(red(), 1000));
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
    let marked = |app: &mut App| -> Vec<Entity> {
        let mut marked = app.world_mut().resource_mut::<Messages<AttackMarked>>();
        marked.drain().map(|marked| marked.unit).collect()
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
    assert_eq!(marked(&mut app), []);
    app.world_mut().entity_mut(mine).insert(life(90));
    let first = Some(Vec2::new(3.0, -2.0));
    assert_eq!(hear(&mut app), (1, first));
    assert_eq!(marked(&mut app), [mine]);
    // Within the quiet, at tick 29, a drop marks nothing, nor does a rise; at tick 30 a drop of
    // the unit moved to (9, 0, 9) marks there.
    app.insert_resource(SimTick::new(Tick::new(29)));
    app.world_mut().entity_mut(mine).insert(life(80));
    assert_eq!(hear(&mut app), (1, first));
    app.insert_resource(SimTick::new(Tick::new(30)));
    app.world_mut().entity_mut(mine).insert(life(95));
    assert_eq!(hear(&mut app), (1, first));
    assert_eq!(marked(&mut app), []);
    let moved = Position::from((9, 0, 9));
    app.world_mut().entity_mut(mine).insert((moved, life(70)));
    assert_eq!(hear(&mut app), (2, Some(Vec2::splat(9.0))));
    assert_eq!(marked(&mut app), [mine]);
    // A unit that becomes the player's hears its life from then on: its first drop marks.
    app.insert_resource(SimTick::new(Tick::new(60)));
    let taken = Owner::new(PlayerSlot::new(1));
    app.world_mut().entity_mut(theirs).insert(taken);
    assert_eq!(hear(&mut app), (2, Some(Vec2::splat(9.0))));
    app.world_mut().entity_mut(theirs).insert(life(40));
    assert_eq!(hear(&mut app), (3, Some(Vec2::splat(5.0))));
    assert_eq!(marked(&mut app), [theirs]);
}

#[test]
fn a_beacon_held_marks_where_it_came_and_pulses_until_it_goes() {
    // A minimap whose beacon's coming is marked yellow and whose beacons pulse each 2 s, a mark of
    // red that turns counterclockwise and never fades. A beacon at the centre, (80, 80), and a unit
    // of no beacon's tag.
    let mut app = test_app::view();
    let yellow = RadarMark {
        colors: [[255, 255, 0, 255]; 2],
        ..red()
    };
    let pulse = BeaconPulse {
        mark: RadarMark {
            fade_ms: 0,
            spin: RadarSpin::Counterclockwise,
            ..red()
        },
        every_ms: NonZeroU32::new(2000).unwrap(),
    };
    let look = Minimap {
        information: Some(yellow),
        pulse: Some(pulse),
        ..Minimap::default()
    };
    app.insert_resource(RadarEvents::new(&look));
    app.insert_resource(SimTick::new(Tick::new(0)));
    let tagged = StatusTags::from([Beacons::TAG]);
    let beacon = app
        .world_mut()
        .spawn((tagged, Position::from((80, 0, 80))))
        .id();
    app.world_mut()
        .spawn((StatusTags::default(), Position::from((10, 0, 10))));
    let hear = |app: &mut App| {
        app.world_mut()
            .run_system_cached(RadarEvents::hear_beacons)
            .unwrap();
    };
    // The beacon comes at tick 0: its event, the last, and it is held from then; a frame after,
    // nothing more.
    hear(&mut app);
    hear(&mut app);
    let events = app.world().resource::<RadarEvents>();
    let centre = Vec2::splat(80.0);
    assert_eq!(
        events.events,
        [RadarEvent {
            at: centre,
            tick: Tick::new(0),
            kind: EventKind::Information,
        }]
    );
    assert_eq!(events.last, Some(centre));
    assert_eq!(
        events.beacons,
        [HeldBeacon {
            entity: beacon,
            at: centre,
            first: Tick::new(0),
        }]
    );
    // Its coming draws yellow at tick 0, where the attack's red stood: (12, 8).
    assert_eq!(at(&drawn(events, 0), [12, 8]), [255, 255, 0]);
    // It pulses 2 s after it came, not before: at tick 60 its corner stands at (120, 80), and at
    // tick 68, 266.7 ms into the pulse, the first corner has turned counterclockwise past straight
    // up, −96°: (80 − 4.18, 80 − 39.78), the cell (7, 4), where a clockwise mark stood at (7, 11).
    // The yellow mark has ended by then.
    assert_eq!(drawn(events, 59), vec![0; 16 * 16 * 4]);
    assert_eq!(at(&drawn(events, 60), [12, 8]), [255, 0, 0]);
    let turned = drawn(events, 68);
    assert_eq!(at(&turned, [7, 4]), [255, 0, 0]);
    assert_eq!(at(&turned, [7, 11]), [0; 3]);
    // It shows while the beacon stands, past every event's life.
    let time = EventTime {
        now: Tick::new(59),
        rate: rate(),
    };
    assert!(events.shows(time));
    // Its tag gone, it pulses no more, nor shows.
    app.world_mut()
        .entity_mut(beacon)
        .insert(StatusTags::default());
    hear(&mut app);
    let events = app.world().resource::<RadarEvents>();
    assert_eq!(events.beacons, []);
    assert!(!events.shows(time));
    assert_eq!(drawn(events, 60), vec![0; 16 * 16 * 4]);
}

#[test]
fn a_modes_mark_is_an_event_of_its_kind_past_those_the_client_held() {
    // The minimap marks an attack, and an information or none.
    let informed = |information| {
        RadarEvents::new(&Minimap {
            attack: Some(AttackMark {
                mark: red(),
                quiet_ms: 10_000,
            }),
            information,
            ..Minimap::default()
        })
    };
    let mark = |mark, x, z| Cue::Mark {
        mark,
        at: Vec3::new(Num::int(x), Num::ONE, Num::int(z)),
    };
    let marked = |information: Option<RadarMark>| {
        let mut app = App::new();
        app.insert_resource(SimTick::new(Tick::new(40)));
        app.insert_resource(MatchRate::new(NonZeroU32::new(10).unwrap()));
        app.insert_resource(informed(information));
        Unpredicted::register(app.world_mut());
        // At tick 40 of 10 a second the client first holds a mark of more than a second ago, which
        // it missed, and one of a second.
        let mut cues = MatchCues::default();
        cues.hold(mark(MinimapMark::Attack, 9, 9), Tick::new(29));
        cues.hold(mark(MinimapMark::Attack, 7, 8), Tick::new(30));
        let entity = app.world_mut().spawn(cues).id();
        app.add_systems(Update, RadarEvents::hear_cues);
        app.update();
        // Two attacks, the second within the quiet an attack of a player's unit would wait, and an
        // information.
        let mut cues = app.world_mut().get_mut::<MatchCues>(entity).unwrap();
        for cue in [
            mark(MinimapMark::Attack, 1, 2),
            mark(MinimapMark::Attack, 3, 4),
            mark(MinimapMark::Information, 5, 6),
        ] {
            cues.hold(cue, Tick::new(41));
        }
        app.update();
        app.update();
        let events = app.world().resource::<RadarEvents>();
        let kinds = events.events.iter().map(|event| (event.kind, event.at));
        (kinds.collect::<Vec<_>>(), events.last)
    };
    let attacks = [
        (EventKind::Attack, Vec2::new(7.0, 8.0)),
        (EventKind::Attack, Vec2::new(1.0, 2.0)),
        (EventKind::Attack, Vec2::new(3.0, 4.0)),
    ];
    let information = (EventKind::Information, Vec2::new(5.0, 6.0));
    let all = [attacks[0], attacks[1], attacks[2], information];
    assert_eq!(marked(Some(red())), (all.to_vec(), Some(information.1)));
    // A minimap of no mark of an information keeps none of it.
    assert_eq!(marked(None), (attacks.to_vec(), Some(attacks[2].1)));
}
