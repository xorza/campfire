use std::collections::BTreeMap;
use std::panic::{self, AssertUnwindSafe};
use std::sync::Arc;

use bevy_ecs::bundle::{Bundle, NoBundleEffect};
use bevy_ecs::change_detection::{CHECK_TICK_THRESHOLD, DetectChangesMut};
use bevy_ecs::component::ComponentId;
use campfire_actions::{ActionSlots, AttackAim, AttackTarget, ProgressDues};
use campfire_capabilities::internals::*;
use campfire_capabilities::{Match, Release};
use campfire_combat::internals::Armed;
use campfire_combat::{
    Combat, CombatBook, CombatRefusal, LastDamage, RecentAttack, RecentAttackers,
};
use campfire_common::{ErrorReport, PlayerSlot, Tick, Ticks};
use campfire_declarations::Role;
use campfire_declarations::internals::BookLoad;
use campfire_deliveries::Deliveries;
use campfire_geometry::{BodyBox, Bounds, Metric};
use campfire_math::{Num, Vec3};
use campfire_names::{Filter, MatchNames, Teams};
use campfire_navigation::OnPath;
use campfire_script::internals::ScriptsWorldInternals;
use campfire_script::{
    ApiError, CapabilityRefusal, FailureKind, NumError, ScriptList, ScriptText, ScriptValue, Unit,
    View,
};
use campfire_sim::internals::SimWorldInternals;
use campfire_sim::{
    Capability, EntityIndex, IdAllocator, Position, Restoring, SimComponent, SimTick, SimWorld,
    SnapshotError, StableId,
};
use campfire_stats::{Level, StatRule, Stats, StatsRefusal};
use campfire_units::internals::Spawn;
use campfire_units::*;
use campfire_values::{
    Allegiance, Block, Named, Names, PackageIndex, Param, PathId, Scalar, Stat, Tag, TagSet, Team,
    TeamSet, TypeScope, UnitTags, UnitType,
};

use crate::arm;

/// A match of stats, combat and vision, with no grid, so the teams that see each unit are the
/// `SeenBy` a test sets, its own team's else; with the stat book a weapon reads, and its types:
/// `melee`, of 10 life that stays when it dies, with a weapon of 2 m; `unit`, of no section; and
/// `bare`, of 1 life and no slot.
fn units_match() -> Match {
    let declared = [Capability::Stats, Capability::Combat, Capability::Vision];
    let mut game = Match::builder(&declared).build();
    Units::name_kinds(&mut game, &[], &["health", "mana"], &[]);
    Combat::load_weapon_stats(&mut game);
    let core = UnitTypeCore::default();
    let melee = Units::load_type(&mut game, TypeScope::Mode, "melee", &core);
    Armed::sparring().give(&mut game, melee);
    Units::load_type(&mut game, TypeScope::Mode, "unit", &core);
    let bare = Units::load_type(&mut game, TypeScope::Mode, "bare", &core);
    Units::give_type(&mut game, bare, Life::full(Num::int(1)));
    game
}

/// A `melee` unit of `team` at `position` with `parts`.
fn melee(
    game: &mut Match,
    position: impl Into<Vec3>,
    team: Team,
    parts: impl Bundle<Effect: NoBundleEffect>,
) -> StableId {
    Spawn::named(game, "melee", position)
        .team(team)
        .parts(parts)
        .place(game)
}

/// A unit of the type `name` of `team` at `position`.
fn spawn_named(game: &mut Match, name: &str, position: impl Into<Vec3>, team: Team) -> StableId {
    Spawn::named(game, name, position).team(team).place(game)
}

#[test]
fn queries_select_living_units_by_filter_and_exact_distance() {
    let mut game = units_match();
    let creep = Units::tagged_type(&mut game, &["creep"], &[]);
    arm(&mut game, creep, Armed::sparring());
    let stone = Units::tagged_type(&mut game, &["creep"], &[]);
    let of = melee(&mut game, (0, 0, 0), Team::new(1), ());
    // Up at y = 9, 3 m away on the ground plane: the nearest.
    let high = melee(&mut game, (0, 9, 3), Team::new(0), ());
    let east = Spawn::of(creep, (4, 0, 0)).place(&mut game);
    let west = melee(&mut game, (-4, 0, 0), Team::new(0), ());
    let edge = melee(&mut game, (0, 0, 5), Team::new(0), ());
    let far = melee(&mut game, (6, 0, 0), Team::new(0), ());
    let ally = melee(&mut game, (1, 0, 0), Team::new(1), ());
    let dead = melee(&mut game, (0, 0, 1), Team::new(0), Dead);
    // Within 2 m, but no target: one untargetable, one invulnerable.
    let hidden = melee(&mut game, (2, 0, 0), Team::new(0), ());
    Units::set_blocks(&mut game, hidden, &[Block::Target]);
    let guarded = melee(&mut game, (-2, 0, 0), Team::new(0), ());
    Units::set_blocks(&mut game, guarded, &[Block::Target, Block::Damage]);
    // Every team sees every enemy, for the queries of what `of`'s team sees.
    for unit in [high, east, west, edge, far, dead, hidden, guarded] {
        game.insert_parts(unit, SeenBy::new(TeamSet::ALL));
    }

    let find = |game: &mut Match, filter: &str| {
        let source = format!(r#"fn probe(ctx, of) {{ ctx.find(of, of.position, 5, "{filter}") }}"#);
        Unit::ids(Units::probe(game, &source, of).unwrap())
    };
    // By stable id; the edge at exactly 5 m is in; the far one, the dead one and the two that are
    // no target are not.
    assert_eq!(find(&mut game, "enemies"), [high, east, west, edge]);
    assert_eq!(find(&mut game, "enemies:creep"), [east]);
    assert_eq!(find(&mut game, "enemies:!creep"), [high, west, edge]);
    assert_eq!(find(&mut game, "enemies:creep:!creep"), []);
    assert_eq!(find(&mut game, "allies"), [of, ally]);
    assert_eq!(find(&mut game, "all"), [of, high, east, west, edge, ally]);
    // At 6 m the far one is in, so the radius kept it out; the dead one and the two that are no
    // target stay out at any radius.
    let within_six = r#"fn probe(ctx, of) { ctx.find(of, of.position, 6, "enemies") }"#;
    let found = Unit::ids(Units::probe(&mut game, within_six, of).unwrap());
    assert_eq!(found, [high, east, west, edge, far]);
    assert!(
        ![dead, hidden, guarded]
            .iter()
            .any(|unit| found.contains(unit))
    );
    // In space, the high one is √(81 + 9) ≈ 9.49 m away: out of reach, and no longer the nearest.
    MapBook::amend(&mut game, |_, map| {
        map.space = Arc::new(MapSpace::from(Metric::Spatial));
    });
    assert_eq!(find(&mut game, "enemies"), [east, west, edge]);
    let nearest = r#"fn probe(ctx, of) { ctx.nearest_visible(of, num(10), "enemies") }"#;
    assert_eq!(
        Unit::ids(Units::probe(&mut game, nearest, of).unwrap()),
        [east]
    );
    MapBook::amend(&mut game, |_, map| {
        map.space = Arc::new(MapSpace::from(Metric::Planar));
    });

    // A query reaches a body to its edge, as an area does: far, at 6 m, with a body of 1 m comes
    // within 5 m. `nearest_visible` reaches from the edge of `of`'s body too, as a weapon's
    // range: 2 m reaches high, 3 m away, only once `of` has a body of 1 m.
    let body = Body::new(Num::int(1)).unwrap();
    game.insert_parts(far, body);
    assert_eq!(find(&mut game, "enemies"), [high, east, west, edge, far]);
    let near_two = r#"fn probe(ctx, of) { ctx.nearest_visible(of, num(2), "enemies") }"#;
    assert_eq!(
        Unit::ids(Units::probe(&mut game, near_two, of).unwrap()),
        []
    );
    game.insert_parts(of, body);
    assert_eq!(
        Unit::ids(Units::probe(&mut game, near_two, of).unwrap()),
        [high]
    );
    // `reaches` measures as `nearest_visible` does, from edge to edge, a box too: high, 3 m from
    // the center of `of`'s body of 1 m, is 2 m from its edge; east, at 4 m with a box of 4 by 2 m,
    // its edge at x = 2, is 1 m from it, either way round, which no sum of radii can say.
    let box_body = BodyBox::new([Num::int(4), Num::int(2)], Num::ZERO).unwrap();
    game.insert_parts(east, Body::of_box(box_body));
    let reaches = |game: &mut Match, from: StableId, to: &str, range: i64| {
        let source = format!(
            r#"fn probe(ctx, of) {{ of.can_reach(ctx.find(of, of.position, 6, "{to}")[0], {range}) }}"#
        );
        Units::probe(game, &source, from)
            .unwrap()
            .as_bool()
            .unwrap()
    };
    let ranges = [2, 1, 0].map(|range| {
        [
            reaches(&mut game, of, "enemies:!creep", range),
            reaches(&mut game, of, "enemies:creep", range),
            reaches(&mut game, east, "enemies", range),
        ]
    });
    assert_eq!(
        ranges,
        [
            [true, true, true],
            [false, true, true],
            [false, false, false]
        ]
    );
    let entity = game.unit_entity(east);
    game.entity_mut(entity).remove::<Body>();

    // The nearest in turn as each despawns, by distance between centers: east and west tie at
    // 4 m, and east has the lower id; far, its body's edge at 5 m as edge's center is, is 6 m
    // away.
    let nearest = r#"fn probe(ctx, of) { ctx.nearest_visible(of, num(5), "enemies") }"#;
    let mut order = Vec::new();
    while let [next] = Unit::ids(Units::probe(&mut game, nearest, of).unwrap())[..] {
        order.push(next);
        let entity = game.unit_entity(next);
        game.despawn(entity);
    }
    assert_eq!(order, [high, east, west, edge, far]);

    // A unit whose life the world does not hold, as a mode's visibility keeps it from a client
    // that does not own it, is still a target, as its body takes its type's life; a body of a type
    // of no life is none.
    let veiled = melee(&mut game, (1, 0, 1), Team::new(0), ());
    let stone = Spawn::of(stone, (0, 0, 2))
        .team(Team::new(0))
        .place(&mut game);
    for unit in [veiled, stone] {
        game.insert_parts(unit, SeenBy::new(TeamSet::ALL));
    }
    let entity = game.unit_entity(veiled);
    game.entity_mut(entity).remove::<Life>();
    assert_eq!(find(&mut game, "enemies"), [veiled]);
    assert_eq!(
        Unit::ids(Units::probe(&mut game, nearest, of).unwrap()),
        [veiled]
    );

    let refusals = [
        (
            r#"ctx.find(of, of.position, 5, "friends")"#,
            ApiError::Unknown(Filter::NAMES),
        ),
        (
            r#"ctx.find(of, of.position, 5, "enemies:boss")"#,
            ApiError::Unknown(Tag::NAMES),
        ),
        (
            r#"ctx.find(of, of.position, -1, "all")"#,
            ApiError::NegativeRadius,
        ),
    ];
    for (call, refusal) in refusals {
        let error = Units::read(&mut game, call, of).unwrap_err();
        assert_eq!(error.kind(), FailureKind::Api(refusal), "{call}: {error:?}");
    }
    // An integer beyond a `Num` fails as the number API's own does.
    let call = r#"ctx.nearest_visible(of, 1 << 40, "all")"#;
    let error = Units::read(&mut game, call, of).unwrap_err();
    assert_eq!(
        error.kind(),
        FailureKind::Raised(Some(NumError::IntegerBeyondNum))
    );
}

#[test]
fn a_position_measures_reach_and_distance_in_the_maps_metric() {
    let mut game = units_match();
    let of = melee(&mut game, (0, 0, 0), Team::new(0), ());
    melee(&mut game, (3, 0, 4), Team::new(1), ());
    melee(&mut game, (0, 12, 3), Team::new(1), ());
    let probe = r#"fn probe(ctx, of) {
        let found = ctx.find(of, of.position, 13, "enemies");
        let near = found[0];
        let up = found[1];
        [of.position.is_within(near.position, 5), of.position.is_within(near.position, 4), of.position.is_within(up.position, 3),
            of.position.is_within(up.position, 12), of.position.is_within(up.position, 13),
            of.position.distance_to(near.position), of.position.distance_to(up.position)]
    }"#;
    // Exactly, as every range. The near one is 5 m away in either metric: 3, 4, 5. The one up at
    // y = 12 is 3 m away on a planar map, and √153 ≈ 12.37 m on a spatial one, 207522701.02 in 24
    // fraction bits.
    let metrics = [
        (Metric::Planar, [true, false, true, true, true], Num::int(3)),
        (
            Metric::Spatial,
            [true, false, false, false, true],
            Num::from_bits(207_522_701),
        ),
    ];
    for (metric, within, distance) in metrics {
        MapBook::amend(&mut game, |_, map| {
            map.space = Arc::new(MapSpace::from(metric));
        });
        let read = Units::probe(&mut game, probe, of)
            .unwrap()
            .cast::<ScriptList>();
        let read_within: Vec<_> = read[..5]
            .iter()
            .map(|reach| reach.as_bool().unwrap())
            .collect();
        assert_eq!(read_within, within, "{metric:?}");
        let read_distance: Vec<_> = read[5..]
            .iter()
            .map(|at| at.clone().cast::<Num>())
            .collect();
        assert_eq!(read_distance, [Num::int(5), distance], "{metric:?}");
    }
    let error = Units::probe(
        &mut game,
        "fn probe(ctx, of) { of.position.is_within(of.position, -1) }",
        of,
    )
    .unwrap_err();
    assert_eq!(error.kind(), FailureKind::Api(ApiError::NegativeRadius));
}

#[test]
fn vectors_add_subtract_and_scale_each_rounded_once() {
    let mut game = units_match();
    let of = melee(&mut game, (0, 0, 0), Team::new(0), ());
    melee(&mut game, (3, 0, 4), Team::new(1), ());
    let probe = r#"fn probe(ctx, of) {
        let d = of.position.direction_to(ctx.find(of, of.position, 6, "enemies")[0].position);
        [d + d, d - d, d * 5, 5 * d, d * (num(1) / 2), (num(1) / 2) * d]
    }"#;
    // The direction to (3, 0, 4) is (0.6, 0, 0.8): 10 066 329.6 and 13 421 772.8 in 24 fraction
    // bits, each rounded once, to 10 066 330 and 13 421 773. Their sum doubles each, the
    // difference is none, and 5 times each is exact. Half of 13 421 773 is 6 710 886.5, a tie,
    // which goes to the even 6 710 886.
    let vector = |x, z| Vec3::new(Num::from_bits(x), Num::ZERO, Num::from_bits(z));
    let read = Units::probe(&mut game, probe, of)
        .unwrap()
        .cast::<ScriptList>();
    let read: Vec<Vec3> = read.into_iter().map(ScriptValue::cast::<Vec3>).collect();
    let five = vector(5 * 10_066_330, 5 * 13_421_773);
    let half = vector(5_033_165, 6_710_886);
    assert_eq!(
        read,
        [
            vector(20_132_660, 26_843_546),
            Vec3::ZERO,
            five,
            five,
            half,
            half
        ]
    );
    // Turned a quarter about the vertical, (x, z) goes to (z, −x), exact; 2³⁸ degrees, whose
    // radians would pass what a number holds, turn as their 184° modulo 360° does.
    let probe = r#"fn probe(ctx, of) {
        let d = of.position.direction_to(ctx.find(of, of.position, 6, "enemies")[0].position);
        [d.rotated(90), d.rotated(1 << 38), d.rotated(184)]
    }"#;
    let read = Units::probe(&mut game, probe, of)
        .unwrap()
        .cast::<ScriptList>();
    let read: Vec<Vec3> = read.into_iter().map(ScriptValue::cast::<Vec3>).collect();
    assert_eq!(read[0], vector(13_421_773, -10_066_330));
    assert_eq!(read[1], read[2]);
    // A vector reads its components, (1, 2.5, −3), and is equal only to a vector of the same.
    let parts = Units::read(
        &mut game,
        "let v = vector(1, num(5) / 2, -3); [v.x, v.y, v.z, v == vector(1, num(5) / 2, -3), v != v, v == vector(1, 2, -3)]",
        of,
    )
    .unwrap()
    .cast::<ScriptList>();
    let components: Vec<Num> = parts[..3].iter().map(|part| part.clone().cast()).collect();
    assert_eq!(
        components,
        [Num::ONE, Num::int(5) / Num::int(2), Num::int(-3)]
    );
    let compared: Vec<_> = parts[3..]
        .iter()
        .map(|part| part.as_bool().unwrap())
        .collect();
    assert_eq!(compared, [true, false, false]);
    // 0.8 × 2³⁹ is about 4.4 × 10¹¹, within a number's 5.5 × 10¹¹; its double is past it, and
    // the sum fails the call.
    let error = Units::read(&mut game,
            r#"let d = of.position.direction_to(ctx.find(of, of.position, 6, "enemies")[0].position) * (1 << 38) * 2; d + d"#,
            of,
        )
        .unwrap_err();
    assert_eq!(error.kind(), FailureKind::Raised(Some(NumError::Overflow)));
}

#[test]
fn the_view_reads_the_maps_bounds_or_the_worlds() {
    let mut game = units_match();
    let view = game.non_send::<View>().clone();
    // A match with no mode has the whole world's bounds; a mode's map gives its own.
    view.read(&mut game);
    assert_eq!(view.bounds(), Bounds::WORLD);
    let bounds = Bounds::new([Num::int(-10), Num::int(-5)], [Num::int(10), Num::int(6)]).unwrap();
    MapBook::amend(&mut game, |_, map| map.bounds = bounds);
    view.read(&mut game);
    assert_eq!(view.bounds(), bounds);

    // A restored unit stands within the map's bounds, as every system keeps it: spawned at the
    // origin and moved to the edge at x = 10, it restores; moved a little past it, though well
    // within the world's bound, it does not.
    let restores = |x: Num| {
        let mut game = units_match();
        MapBook::amend(&mut game, |_, map| map.bounds = bounds);
        PlayArea::set(&mut game, bounds);
        let id = spawn_named(&mut game, "unit", Vec3::ZERO, Team::new(0));
        *game.part_mut::<Position>(id) = Position::from(Vec3::new(x, Num::ZERO, Num::ZERO));
        let mut snapshot = Vec::new();
        game.snapshot(&mut snapshot);
        let mut fresh = units_match();
        MapBook::amend(&mut fresh, |_, map| map.bounds = bounds);
        let unit = |game: &Match| Units::type_named(game, "unit");
        assert_eq!(unit(&fresh), unit(&game));
        Release::clear(&mut fresh);
        let restored = fresh.restore(&snapshot);
        restored.map(drop).map_err(|error| (error, id))
    };
    assert_eq!(restores(Num::int(10)), Ok(()));
    let (error, unit) = restores(Num::int(10) + Num::EPSILON).unwrap_err();
    let past = SnapshotError::Invalid {
        ty: Position::NAME,
        id: Some(unit),
    };
    assert_eq!(error, past);
}

#[test]
fn a_read_fills_again_the_rows_whose_parts_changed_came_or_went() {
    // A read keeps the row of each unit whose parts did not change since the last read, and a
    // debug build checks every read against one that fills every row. A part that only goes
    // away, and a team an entity gains, change no part's tick, only the unit's archetype. The
    // loose unit loses its team at once, as no spawn makes a unit of no team.
    let mut game = units_match();
    let of = melee(&mut game, (0, 0, 0), Team::new(0), ());
    let other = melee(&mut game, (3, 0, 4), Team::new(1), ());
    let loose = spawn_named(&mut game, "unit", (1, 0, 0), Team::new(1));
    let loose_entity = game.unit_entity(loose);
    game.entity_mut(loose_entity).remove::<Team>();
    let value =
        |game: &mut Match, unit, expression: &str| Units::read(game, expression, unit).unwrap();
    let enemies = |game: &mut Match| {
        Unit::ids(value(
            game,
            of,
            r#"ctx.find(of, of.position, 100, "enemies")"#,
        ))
    };
    assert_eq!(enemies(&mut game), [other]);
    assert!(value(&mut game, other, "of.is_alive").as_bool().unwrap());

    let entity = game.unit_entity(other);
    game.entity_mut(entity).insert(Dead);
    assert!(!value(&mut game, other, "of.is_alive").as_bool().unwrap());
    assert_eq!(enemies(&mut game), []);
    game.entity_mut(entity).remove::<Dead>();
    assert!(value(&mut game, other, "of.is_alive").as_bool().unwrap());
    assert_eq!(enemies(&mut game), [other]);

    // The entity with no team is no unit until it gains one; one that loses its team is none.
    game.entity_mut(loose_entity).insert(Team::new(1));
    assert!(value(&mut game, loose, "of.is_alive").as_bool().unwrap());
    game.entity_mut(entity).remove::<Team>();
    assert_eq!(enemies(&mut game), []);
    assert!(game.non_send::<View>().row(other).is_none());

    // Bevy's check of the world's change ticks, once they advanced past its threshold, makes the
    // next read fill every row, as it clamps old ticks but not the view's last read: a move
    // that hid from change detection shows then, where a debug read's check would fail. The
    // tick that runs then makes the check, as a schedule's run does, so a later check finds it
    // done.
    let mut position = game.get_mut::<Position>(loose_entity).unwrap();
    *position.bypass_change_detection() = Position::from((2, 0, 0));
    for _ in 0..CHECK_TICK_THRESHOLD {
        game.increment_change_tick();
    }
    game.step();
    assert!(game.check_change_ticks().is_none());
    let moved = value(&mut game, loose, "of.position");
    assert_eq!(moved.cast::<Vec3>(), Vec3::from((2, 0, 0)));
}

#[test]
fn a_load_in_place_drops_the_rows_of_units_the_save_lacks() {
    // Each read here is one of a build with no debug assertions, whose reader is the one a
    // server runs: `b` comes into the view in the last read before the load, the save lacks it,
    // and the read after the load visits the rows the view holds, so its row goes.
    let mut game = units_match();
    let ids = |game: &Match| -> Vec<StableId> {
        let view = game.non_send::<View>();
        view.rows().units().iter().map(|row| row.id).collect()
    };
    let a = melee(&mut game, (0, 0, 0), Team::new(0), ());
    ViewReader::read_plain(&mut game);
    let mut snapshot = Vec::new();
    game.snapshot(&mut snapshot);
    let b = melee(&mut game, (3, 0, 4), Team::new(1), ());
    ViewReader::read_plain(&mut game);
    assert_eq!(ids(&game), [a, b]);
    Release::clear(&mut game);
    game.restore(&snapshot).unwrap();
    ViewReader::read_plain(&mut game);
    assert_eq!(ids(&game), [a]);
    assert!(game.non_send::<View>().row(b).is_none());
    // A read with its check agrees, and leaves the reader as the plain one does.
    game.read_view();
    assert_eq!(ids(&game), [a]);

    // A unit that despawns is recorded once, whatever count of its parts the sources read, and
    // two in the order they went; the next read drops their rows.
    let c = melee(&mut game, (1, 0, 1), Team::new(1), ());
    ViewReader::read_plain(&mut game);
    assert_eq!(ids(&game), [a, c]);
    assert_eq!(ViewReader::pending_removals(&game), []);
    for unit in [c, a] {
        let entity = game.unit_entity(unit);
        game.despawn(entity);
    }
    assert_eq!(ViewReader::pending_removals(&game), [c, a]);
    ViewReader::read_plain(&mut game);
    assert_eq!(ids(&game), []);
    assert_eq!(ViewReader::pending_removals(&game), []);
}

#[test]
fn a_handle_reads_its_units_fields_as_the_view_read_them() {
    let mut game = units_match();
    let window = ("help_window_ms", Scalar::Int(2000));
    let range = ("aggro_range", Scalar::Decimal(Num::int(7)));
    let hero = Units::tagged_type(&mut game, &["avatar"], &[window, range]);
    arm(&mut game, hero, Armed::sparring());
    // On a path, but the scene has no `navigation`, which binds `unit.path`.
    let owner = Owner::new(PlayerSlot::new(2));
    let path = OnPath::new(PathId::new(0));
    let body = Body::new(Num::from_bits(3 << (Num::FRAC_BITS - 2))).unwrap();
    let spawn = SpawnPoint::new(Vec3::from((5, 0, -5)));
    let of = Spawn::of(hero, (0, 0, 0))
        .parts((owner, path, body, spawn))
        .place(&mut game);
    let near = melee(&mut game, (3, 0, 4), Team::new(1), ());
    let recent = melee(&mut game, (9, 0, 0), Team::new(1), ());
    let fallen = melee(&mut game, (9, 0, 1), Team::new(1), Dead);
    let bare = spawn_named(&mut game, "bare", (9, 0, 2), Team::new(1));
    let entity = game.unit_entity(of);
    ProgressDues::change_unit(&mut game, of, |progress, dues| {
        progress.set_attack_target(Some(AttackTarget::ordered(AttackAim::Enemy(near))), dues);
    });

    // At 30 ticks a second, 2000 ms is 60 ticks: in tick 100, a strike in tick 40 is recent, and
    // one in tick 39 is not; a dead attacker is never returned.
    game.insert_resource(SimTick::new(Tick::new(100)));
    let index = game.resource::<EntityIndex>();
    let mut attackers = RecentAttackers::default();
    // A strike later than the view's tick, as a rollback can leave, is not recent either.
    for (source, tick) in [(near, 39), (recent, 40), (fallen, 100), (bare, 101)] {
        attackers.record(
            RecentAttack {
                source,
                tick: Tick::new(tick),
            },
            index,
            None,
        );
    }
    attackers.take_damage(LastDamage {
        player: Some(PlayerSlot::new(3)),
        unit_type: Some(*game.part::<UnitType>(near)),
    });
    *game.get_mut::<RecentAttackers>(entity).unwrap() = attackers;

    let read = |game: &mut Match, expression: &str| Units::read(game, expression, of);
    let value = |game: &mut Match, expression: &str| read(game, expression).unwrap();
    assert!(value(&mut game, "of.is_avatar").as_bool().unwrap());
    assert!(value(&mut game, "of.is_alive").as_bool().unwrap());
    assert_eq!(value(&mut game, "of.owner.player_slot").as_int(), Some(2));
    // A match with no `navigation` binds no `unit.path`.
    let unbound = read(&mut game, "of.path").unwrap_err();
    let unbound = ErrorReport::of(&unbound).to_string();
    assert!(
        unbound.contains("Unknown property 'path' - a getter is not registered for type 'Unit'"),
        "{unbound}"
    );
    // A unit's own team sees it.
    assert!(value(&mut game, "of.can_see(of)").as_bool().unwrap());
    // Its body's radius, 0.75 m; a unit with no body has none.
    let radius = |game: &mut Match, unit| {
        let source = "fn probe(ctx, of) { of.radius }";
        Units::probe(game, source, unit).unwrap().cast::<Num>()
    };
    assert_eq!(radius(&mut game, of), body.radius().unwrap());
    assert_eq!(radius(&mut game, near), Num::ZERO);
    // Where it spawned, which a delivery has none of.
    let spawn_position = |game: &mut Match, unit| {
        let source = "fn probe(ctx, of) { of.spawn_position }";
        Units::probe(game, source, unit).unwrap()
    };
    assert_eq!(spawn_position(&mut game, of).cast::<Vec3>(), spawn.get());
    let unit_type = Units::type_named(&game, "unit").unwrap();
    let delivery = Deliveries::spawn_of(&mut game, of, unit_type, (1, 0, 0), ());
    assert!(spawn_position(&mut game, delivery).is_unit());
    assert_eq!(
        value(&mut game, "of.params.help_window_ms").as_int(),
        Some(2000)
    );
    assert_eq!(
        value(&mut game, "of.params.aggro_range").cast::<Num>(),
        Num::int(7)
    );
    assert_eq!(
        value(&mut game, "of.attack_range").cast::<Num>(),
        Num::int(2)
    );
    assert!(
        value(&mut game, "of.attack_target.is_enemy_of(of)")
            .as_bool()
            .unwrap()
    );
    assert!(
        !value(&mut game, "of.attack_target.is_avatar")
            .as_bool()
            .unwrap()
    );
    assert!(
        value(&mut game, "of.attack_target != () && of != ()")
            .as_bool()
            .unwrap()
    );
    let attackers = value(&mut game, "of.recent_attackers(2000)");
    assert_eq!(Unit::ids(attackers), [recent]);
    // Its last damage was player 3's, of a unit of `near`'s type; a unit of no damage has none.
    assert_eq!(
        value(&mut game, "of.last_damaged_by.player_slot").as_int(),
        Some(3)
    );
    let by_type = value(&mut game, "of.last_damaged_by_type").cast::<ScriptText>();
    assert_eq!(by_type.as_str(), "melee");
    assert!(
        Units::probe(
            &mut game,
            "fn probe(ctx, of) { of.last_damaged_by == () && of.last_damaged_by_type == () }",
            near
        )
        .unwrap()
        .as_bool()
        .unwrap()
    );
    // 2034 ms is 61.02 ticks, up to 62: tick 39 is in.
    let attackers = value(&mut game, "of.recent_attackers(2034)");
    assert_eq!(Unit::ids(attackers), [near, recent]);

    let refusals = [
        ("of.params.gold", ApiError::Unknown(Param::NAMES)),
        ("of.recent_attackers(-1)", ApiError::NegativeTime),
    ];
    for (expression, refusal) in refusals {
        let error = read(&mut game, expression).unwrap_err();
        assert_eq!(error.kind(), FailureKind::Api(refusal), "{expression}");
    }
    // A mode that remembers a strike 62 ticks answers that window, 2034 ms, and refuses one a
    // tick longer, 2067 ms, 62.01 ticks up to 63, as it holds no strike that old.
    CombatBook::amend(&mut game, |_, book| {
        book.set_attackers_kept(Some(Ticks::new(62)));
    });
    let attackers = value(&mut game, "of.recent_attackers(2034)");
    assert_eq!(Unit::ids(attackers), [near, recent]);
    let error = read(&mut game, "of.recent_attackers(2067)").unwrap_err();
    assert_eq!(
        error.kind(),
        FailureKind::Api(CombatRefusal::WindowPastKept.refused()),
        "{error:?}"
    );
    let error = Units::probe(&mut game, "fn probe(ctx, of) { of.attack_range }", bare).unwrap_err();
    assert_eq!(
        error.kind(),
        FailureKind::Api(CombatRefusal::NoAttack.refused()),
        "{error:?}"
    );

    // A target the view did not read is `()`.
    let entity = game.unit_entity(near);
    game.despawn(entity);
    assert!(
        value(&mut game, "of.attack_target == ()")
            .as_bool()
            .unwrap()
    );
}

#[test]
fn a_handle_reads_its_units_level_pools_and_stats() {
    let mut game = units_match();
    // Level 3, with armor 25 and health 10, the mode's stats; its health pool of 10, 4 taken,
    // and no mana pool. One unit has no pool; a delivery, which is no body, has no stats.
    let rules = ["armor", "health"].map(|name| (Stat::named(name).unwrap(), StatRule::default()));
    Stats::load_rules(&mut game, &BTreeMap::from(rules));
    let melee_type = Units::type_named(&game, "melee").unwrap();
    Stats::give_type_stats(&mut game, melee_type, &[Num::int(25), Num::int(10)]);
    let of = melee(&mut game, (0, 0, 0), Team::new(0), Level::new(3).unwrap());
    let entity = game.unit_entity(of);
    let mut life = game.get_mut::<Life>(entity).unwrap();
    life.take(Num::int(4));
    let shell = spawn_named(&mut game, "unit", (2, 0, 0), Team::new(1));
    let unit_type = Units::type_named(&game, "unit").unwrap();
    let bare = Deliveries::spawn_of(&mut game, of, unit_type, (1, 0, 0), ());
    // The refresh derives the stats.
    game.step();

    let read = |game: &mut Match, unit, expression: &str| Units::read(game, expression, unit);
    let value = |game: &mut Match, expression: &str| read(game, of, expression).unwrap();
    assert_eq!(value(&mut game, "of.level").as_int(), Some(3));
    assert_eq!(
        value(&mut game, r#"of.pool("health")"#).cast::<Num>(),
        Num::int(6)
    );
    assert_eq!(
        value(&mut game, r#"of.pool_max("health")"#).cast::<Num>(),
        Num::int(10)
    );
    assert_eq!(
        value(&mut game, r#"of.stat("armor")"#).cast::<Num>(),
        Num::int(25)
    );
    assert_eq!(
        value(&mut game, r#"of.stat("health")"#).cast::<Num>(),
        Num::int(10)
    );

    let refusals = [
        (of, r#"of.stat("spirit")"#, ApiError::Unknown(StatId::NAMES)),
        (bare, "of.level", StatsRefusal::NoStats.refused()),
        (bare, r#"of.stat("armor")"#, StatsRefusal::NoStats.refused()),
        (of, r#"of.pool("mana")"#, StatsRefusal::NoPool.refused()),
        (
            of,
            r#"of.pool_max("rage")"#,
            ApiError::Unknown(PoolId::NAMES),
        ),
        (
            shell,
            r#"of.pool("health")"#,
            StatsRefusal::NoPool.refused(),
        ),
        (
            shell,
            r#"of.pool_max("health")"#,
            StatsRefusal::NoPool.refused(),
        ),
    ];
    for (unit, expression, refusal) in refusals {
        let error = read(&mut game, unit, expression).unwrap_err();
        assert_eq!(
            error.kind(),
            FailureKind::Api(refusal),
            "{expression}: {error:?}"
        );
    }
}

#[test]
fn a_unit_type_name_is_one_types_only_in_its_scope() {
    let mut game = Match::builder(&[Capability::Stats, Capability::Combat])
        .role(Role::Rules)
        .build();
    let data = UnitTypeCore::default();
    let mut load = |scope, name| Units::load_type(&mut game, scope, name, &data);
    let first = load(TypeScope::Mode, "grunt");
    let second = load(TypeScope::Mode, "tower");
    // A package's own scope holds a `grunt` of its own, which a mode name does not reach.
    let theirs = load(TypeScope::Package(PackageIndex::new(1)), "grunt");
    // A scope names a type once.
    let repeated = Units::change_types(&mut game, |_, types| {
        let scope = TypeScope::Package(PackageIndex::new(1));
        let origin = TypeOrigin {
            package: PackageIndex::new(1),
            name: "grunt".into(),
        };
        types.load(scope, origin, &data)
    });
    assert_eq!(repeated, Err(TypesError::Repeated("grunt".to_owned())));
    let names = game.resource::<MatchNames>();
    assert_eq!(
        (
            names.named((TypeScope::Mode, "grunt")),
            names.named((TypeScope::Mode, "tower"))
        ),
        (Some(first), Some(second))
    );
    assert_eq!(names.named::<UnitType>((TypeScope::Mode, "wolf")), None);
    let types = names.table::<UnitType>().unwrap();
    assert_eq!(
        types.named((TypeScope::Package(PackageIndex::new(1)), "grunt")),
        Some(theirs)
    );
    assert_eq!(
        types.named((TypeScope::Package(PackageIndex::new(2)), "grunt")),
        None
    );
    assert_ne!(theirs, first);
    // Each type's origin: its package and its name there.
    Units::seal_once(&mut game);
    let origins = game.resource::<TypeOriginBook>();
    let origin = |unit_type| {
        let origin = origins.of(unit_type);
        (origin.package.get(), &*origin.name)
    };
    assert_eq!(
        [first, second, theirs].map(origin),
        [(0, "grunt"), (0, "tower"), (1, "grunt")]
    );
    let every: Vec<UnitType> = origins.iter().map(|(unit_type, _)| unit_type).collect();
    assert_eq!(every, [first, second, theirs]);
}

#[test]
fn an_entity_is_of_the_one_kind_its_marker_names() {
    let mut game = units_match();
    let unit = spawn_named(&mut game, "unit", (0, 0, 0), Team::new(0));
    let entity = game.unit_entity(unit);
    let empty = game.spawn_empty().id();
    let kinds = game.resource::<EntityKinds>();
    let body = game.components().component_id::<BodyUnit>();
    assert_eq!(kinds.of(game.entity(entity)), body);
    assert_eq!(kinds.of(game.entity(empty)), None);
    // A restore puts untrusted values in: the hook leaves the rule to the restore checks, and
    // the body unit's own check refuses a unit of a second kind.
    let restored = spawn_named(&mut game, "unit", (1, 0, 0), Team::new(0));
    let restored = game.unit_entity(restored);
    game.insert_resource(Restoring);
    game.entity_mut(restored).insert(DeliveryEntity);
    game.remove_resource::<Restoring>();
    assert!(BodyUnit.check(&game, entity));
    assert!(!BodyUnit.check(&game, restored));
    // Outside a restore, a second kind is a logic error.
    let second = panic::catch_unwind(AssertUnwindSafe(|| {
        game.entity_mut(entity).insert(DeliveryEntity);
    }));
    let message = second.unwrap_err();
    let message = message.downcast_ref::<String>().unwrap();
    assert!(message.starts_with("an entity is of one kind"), "{message}");
}

#[test]
fn a_unit_holds_its_types_tags_on_every_path_in_a_match_without_stats() {
    // A match of the core alone, a unit of a type tagged `creep`: spawned, restored, and given its
    // state alone, as a client's replication gives it, it holds its type's tag each way.
    let start = || {
        let mut game = Match::builder(&[]).role(Role::Rules).build();
        let creep = Units::tagged_type(&mut game, &["creep"], &[]);
        let hero = Units::tagged_type(&mut game, &["avatar"], &[]);
        (game, creep, hero)
    };
    let (mut game, creep, hero) = start();
    let spawned = Spawn::of(creep, (0, 0, 0)).place(&mut game);
    let own = game.resource::<TagBook>().own(creep);
    assert_eq!(own.iter().count(), 1);
    // Its type's own tags say whether a unit is an avatar, and a type the book was not given
    // has none.
    let unloaded = UnitType::new(2);
    let book = game.resource::<TagBook>();
    assert_eq!(
        [hero, creep, unloaded].map(|unit_type| book.is_avatar(unit_type)),
        [true, false, false]
    );
    assert_eq!(book.own(unloaded), TagSet::NONE);
    let tags = |game: &Match, id| {
        game.get::<UnitTags>(game.unit_entity(id))
            .map(|tags| tags.tags)
    };
    assert_eq!(tags(&game, spawned), Some(own));
    let (mut restored, ..) = start();
    Release::restore_into(&game, &mut restored);
    assert_eq!(tags(&restored, spawned), Some(own));
    let id = game.resource_mut::<IdAllocator>().allocate();
    let received = (
        id,
        BodyUnit,
        creep,
        Position::from(Vec3::ZERO),
        Team::new(0),
    );
    let received = game.spawn(received).id();
    assert_eq!(
        game.get::<UnitTags>(received).map(|tags| tags.tags),
        Some(own)
    );
    // A unit of a type tagged `avatar` is marked an avatar exactly while its type is one, from
    // its spawn on.
    let spawned_hero = Spawn::of(hero, (0, 0, 0)).place(&mut game);
    let avatars =
        [spawned_hero, spawned].map(|id| game.entity(game.unit_entity(id)).contains::<Avatar>());
    assert_eq!(avatars, [true, false]);
    assert!(!game.entity(received).contains::<Avatar>());
    game.entity_mut(received).insert(hero);
    assert!(game.entity(received).contains::<Avatar>());
    game.entity_mut(received).insert(creep);
    assert!(!game.entity(received).contains::<Avatar>());
}

#[test]
fn a_unit_of_a_type_of_variations_takes_its_draws_body_and_a_restore_keeps_it() {
    // A type of three variations, circles of 1, 2 and 3 m, its type's body their bound: each of
    // 24 spawns draws one variation on the stream of its own stable id and takes its body, and a
    // restore keeps each; a type of no variations takes its own body and no `Variation`.
    let start = || {
        let mut game = Match::builder(&[]).role(Role::Rules).build();
        let core = UnitTypeCore::default();
        let varied = Units::load_type(&mut game, TypeScope::Mode, "varied", &core);
        let plain = Units::load_type(&mut game, TypeScope::Mode, "plain", &core);
        let circle = |radius| BodyShape::circle(Num::int(radius)).unwrap();
        let forms = [1, 2, 3].map(|radius| BodyForm::new(circle(radius), Layer::FIRST));
        let variations = Variations::new(forms).unwrap();
        Units::give_type(&mut game, varied, variations.bound());
        Units::give_type(&mut game, varied, variations);
        Units::give_type(&mut game, plain, forms[0]);
        (game, varied, plain, forms)
    };
    let (mut game, varied, plain, forms) = start();

    // The bound is the least body that holds each variation: of circles the widest, else a box of
    // the greatest width and the greatest depth, a circle counted as the square of its diameter,
    // at the tallest height; and no variations, more than 256, layers apart and a bound no box
    // takes are refused (04-capabilities/00-overview.md, The type's body bounds its variations).
    let circle = |radius| BodyShape::circle(Num::int(radius)).unwrap();
    let boxed = |width, depth| BodyShape::box_sized([Num::int(width), Num::int(depth)]).unwrap();
    let bound = |shapes: &[BodyShape]| {
        Variations::new(
            shapes
                .iter()
                .map(|&shape| BodyForm::new(shape, Layer::FIRST)),
        )
        .map(|variations| variations.bound().shape())
    };
    assert_eq!(bound(&[circle(1), circle(3), circle(2)]), Ok(circle(3)));
    assert_eq!(bound(&[boxed(20, 2), boxed(12, 12)]), Ok(boxed(20, 12)));
    assert_eq!(bound(&[boxed(6, 6), circle(4)]), Ok(boxed(8, 8)));
    assert_eq!(bound(&[circle(4), boxed(6, 6)]), Ok(boxed(8, 8)));
    assert_eq!(bound(&[circle(2), boxed(6, 3)]), Ok(boxed(6, 4)));
    let raised = |shape: BodyShape, height| shape.raised(Num::int(height)).unwrap();
    assert_eq!(
        bound(&[raised(circle(2), 1), raised(circle(1), 3)]),
        Ok(raised(circle(2), 3))
    );
    assert_eq!(bound(&[boxed(20, 2)]), Ok(boxed(20, 2)));
    // A circle of 2,048 m is a square of 4,096 m, whose diagonal is past the 4,094 m a box takes.
    assert_eq!(
        bound(&[circle(2048), boxed(1, 1)]),
        Err(UnitTypeError::VariationBound)
    );
    assert_eq!(bound(&[circle(2048), circle(1)]), Ok(circle(2048)));
    assert_eq!(bound(&[]), Err(UnitTypeError::VariationCount(0)));
    assert_eq!(bound(&[circle(1); 256]), Ok(circle(1)));
    assert_eq!(
        bound(&[circle(1); 257]),
        Err(UnitTypeError::VariationCount(257))
    );
    let apart = [Layer::FIRST, Layer::new(1)].map(|layer| BodyForm::new(circle(1), layer));
    assert_eq!(
        Variations::new(apart).map(|variations| variations.len()),
        Err(UnitTypeError::VariationLayers)
    );

    let units: Vec<StableId> = (0..24)
        .map(|at| Spawn::of(varied, (at, 0, 0)).place(&mut game))
        .collect();
    let drawn = |game: &Match| -> Vec<u8> {
        let variation = |&id| game.part::<Variation>(id).get();
        units.iter().map(variation).collect()
    };
    // As the stream of each unit's id draws them, each of the three among them.
    let variations = drawn(&game);
    assert_eq!(
        variations,
        [
            1, 1, 1, 1, 2, 2, 2, 0, 1, 1, 1, 0, 2, 2, 1, 0, 1, 2, 0, 1, 1, 2, 2, 2
        ]
    );
    for (&id, &variation) in units.iter().zip(&variations) {
        let body = forms[usize::from(variation)].at(Num::ZERO);
        assert_eq!(*game.part::<Body>(id), body, "{id:?}");
    }
    let lone = Spawn::of(plain, (0, 0, 9)).place(&mut game);
    assert!(game.try_part::<Variation>(lone).is_none());
    assert_eq!(*game.part::<Body>(lone), forms[0].at(Num::ZERO));
    let (mut restored, ..) = start();
    Release::restore_into(&game, &mut restored);
    assert_eq!(drawn(&restored), variations);

    // A snapshot of a unit of the type that holds no variation, one past its type's three, or a
    // unit of the plain type that holds one, is refused at that unit.
    let invalid = |id| {
        Some(SnapshotError::Invalid {
            ty: Variation::NAME,
            id: Some(id),
        })
    };
    let entity = game.unit_entity(units[0]);
    game.entity_mut(entity).remove::<Variation>();
    assert_eq!(
        Release::refusal_into(&game, &mut start().0),
        invalid(units[0])
    );
    game.insert_parts(units[0], Variation::new(3));
    assert_eq!(
        Release::refusal_into(&game, &mut start().0),
        invalid(units[0])
    );
    game.insert_parts(units[0], Variation::new(2));
    game.insert_parts(lone, Variation::new(0));
    assert_eq!(Release::refusal_into(&game, &mut start().0), invalid(lone));
}

#[test]
fn a_spawn_refuses_a_side_the_match_has_not() {
    // Two teams of a player slot each: player 0 plays for the first, player 1 for the second.
    let mut game = units_match();
    let mut names = Names::default();
    for name in ["north", "south"] {
        names.add(name);
    }
    let teams = Teams::new(Arc::new(names), [1, 1], vec![Team::new(0), Team::new(1)]);
    MatchNames::amend(&mut game, |_, names| names.set_teams(Arc::new(teams)));
    let spawn = |game: &mut Match, team, owner: Option<u32>| {
        let spawn = Spawn::named(game, "unit", (0, 0, 0)).team(Team::new(team));
        let spawn = match owner {
            Some(slot) => spawn.owner(PlayerSlot::new(slot)),
            None => spawn,
        };
        spawn.place(game)
    };
    // A unit spawns for a team of the match, owned by none or by a player of that team.
    for (team, owner) in [(0, Some(0)), (1, Some(1)), (0, None), (1, None)] {
        let unit = spawn(&mut game, team, owner);
        let side = Allegiance {
            team: Team::new(team),
            owner: owner.map(PlayerSlot::new),
        };
        assert_eq!(game.allegiance_of(unit), Some(side));
    }
    // An owner who plays for the other team, or for none, and a team past the match's two are
    // each refused in every build, where the next restore alone would refuse the unit.
    let refused = |game: &mut Match, team, owner| {
        let spawned = panic::catch_unwind(AssertUnwindSafe(|| spawn(game, team, owner)));
        *spawned.unwrap_err().downcast_ref::<&str>().unwrap()
    };
    let off_team = "a unit stands on its owner's team or on one of no player";
    assert_eq!(refused(&mut game, 1, Some(0)), off_team);
    assert_eq!(refused(&mut game, 0, Some(1)), off_team);
    assert_eq!(refused(&mut game, 0, Some(2)), off_team);
    let no_team = "a unit's team is one of the match's";
    assert_eq!(refused(&mut game, 2, None), no_team);
    assert_eq!(refused(&mut game, 2, Some(0)), no_team);
}

#[test]
fn a_spawn_gives_its_declared_parts_in_one_move() {
    // A melee unit spawns with its core and the parts combat, stats and actions declare for it,
    // `Life`, `Level` and `ActionSlots` among them: written at once after its kind, they reach
    // one archetype only, the unit's, where a part or the core put on alone would leave an
    // archetype of each before the last.
    let mut game = units_match();
    melee(&mut game, (0, 0, 0), Team::new(0), ());
    let holding = |game: &Match, id: Option<ComponentId>| {
        let id = id.expect("a declared part's component");
        let archetypes = game.archetypes().iter();
        archetypes
            .filter(|archetype| archetype.contains(id))
            .count()
    };
    let components = game.components();
    let parts = [
        components.component_id::<UnitType>(),
        components.component_id::<Position>(),
        components.component_id::<Life>(),
        components.component_id::<Level>(),
        components.component_id::<ActionSlots>(),
    ];
    assert_eq!(parts.map(|id| holding(&game, id)), [1; 5]);
}

mod entity_kinds;
mod tag_book;
mod unit_grid;
mod unit_types;

#[test]
fn a_timed_life_ends_with_the_tick_before_its_end_also_after_a_restore() {
    // A life that ends at time 3 despawns as tick 2 ends: it lives through ticks 0, 1 and 2. The
    // index of the lives that end gives the unit due at tick 2 alone. A match of the rules alone,
    // which runs no script, ends it as a server's does, as it computes the state.
    let rules = || {
        let mut game = Match::builder(&[]).role(Role::Rules).build();
        Units::load_type(&mut game, TypeScope::Mode, "unit", &UnitTypeCore::default());
        game
    };
    let lived = |restore: bool, of: &dyn Fn() -> Match| {
        let mut game = of();
        let id = Spawn::named(&game, "unit", (0, 0, 0))
            .parts(Lifespan::until(Tick::new(3)))
            .place(&mut game);
        game.step();
        if restore {
            // A restore's write of the unit pushes it as a spawn's does.
            let mut snapshot = Vec::new();
            game.snapshot(&mut snapshot);
            let mut fresh = of();
            Release::clear(&mut fresh);
            fresh.restore(&snapshot).unwrap();
            game = fresh;
        }
        let mut alive = Vec::new();
        for _ in 1..5 {
            alive.push(game.entity_of(id).is_some());
            game.step();
        }
        alive
    };
    // Before ticks 1, 2, 3 and 4: alive, alive, gone, gone.
    let matches: [&dyn Fn() -> Match; 2] = [&units_match, &rules];
    for of in matches {
        assert_eq!(lived(false, of), [true, true, false, false]);
        assert_eq!(lived(true, of), [true, true, false, false]);
    }
    // A dead unit's life waits, as its death owns it: dead past its end it stays, and once it
    // lives again, before tick 3, its life ends as that tick ends.
    let mut game = units_match();
    let id = Spawn::named(&game, "unit", (0, 0, 0))
        .parts((Lifespan::until(Tick::new(3)), Dead))
        .place(&mut game);
    let mut alive = Vec::new();
    for tick in 0..5 {
        if tick == 3 {
            let entity = game.unit_entity(id);
            game.entity_mut(entity).remove::<Dead>();
        }
        alive.push(game.entity_of(id).is_some());
        game.step();
    }
    // Before ticks 0 to 4: alive through its end while dead, and gone after the tick it lived
    // again.
    assert_eq!(alive, [true, true, true, true, false]);

    // A dead unit's timed death waits too: due at tick 2 while dead, it comes due as the unit
    // lives again before tick 3, and that tick's deaths find it.
    let mut game = units_match();
    let id = melee(
        &mut game,
        (0, 0, 0),
        Team::new(0),
        (TimedDeath::at(Tick::new(2)), Dead),
    );
    let mut dead = Vec::new();
    for tick in 0..5 {
        if tick == 3 {
            let entity = game.unit_entity(id);
            game.entity_mut(entity).remove::<Dead>();
        }
        dead.push(game.try_part::<Dead>(id).is_some());
        game.step();
    }
    // Before ticks 0 to 4: dead through its death's tick, living as it lived again, and dead after
    // that tick.
    assert_eq!(dead, [true, true, true, false, true]);
}
