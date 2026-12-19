//! A crusher that drives through and over the units its crush selects
//! (04-capabilities/navigation.md, A type may crush; 04-capabilities/navigation.md, A crush is the
//! crusher's action).

use std::num::NonZeroU64;

use campfire_abilities::{Abilities, CastData};
use campfire_actions::{ActionData, ActionKeys, Actions, Targeting};
use campfire_capabilities::Match;
use campfire_capabilities::internals::*;
use campfire_common::Ticks;
use campfire_math::{Num, Vec3};
use campfire_names::Filter;
use campfire_navigation::{
    CrushActionData, CrushSpec, DeckBook, DeckLayer, DrivenOver, Navigation, ToppleData, Toppled,
    Trampled, Trampler, Walker,
};
use campfire_sim::internals::SimWorldInternals;
use campfire_sim::{Capability, MatchRate, Position, SimTick, SimWorld, StableId};
use campfire_stats::Stats;
use campfire_units::internals::Spawn;
use campfire_units::{
    BodyForm, BodyShape, Destination, Facing, Layer, Lifespan, MoveStep, UnitTypeCore, Units,
};
use campfire_values::{ActionId, FilterData, PackageIndex, PackagePath, Team, TypeScope};

use super::{AIR, ground};

/// The crush's hook: the unit it drives over takes 1 of damage, so a test counts the crushes.
const CRUSH_SCRIPT: &str = r#"
fn on_resolve(ctx, crusher, crushed) {
    ctx.damage(crushed, "true", 1);
}
"#;

/// The action `crush` of the match, which runs the crush's hook.
pub(super) fn crush_action(game: &mut Match) -> ActionId {
    let script = Units::compile_hooked(game, CRUSH_SCRIPT).unwrap();
    let unit = || Targeting::Unit(vec![FilterData::parse("all").unwrap()]);
    let data = ActionData {
        keys: ActionKeys {
            script: Some(PackagePath::parse("crush.rhai").unwrap()),
            ..ActionData::of(unit(), CastData::default()).keys
        },
        section: Box::new(CrushActionData::default()),
        ..ActionData::of(unit(), CastData::default())
    };
    let mode = PackageIndex::MODE;
    Actions::load(game, mode, "crush", &data, Some(script), 1).unwrap()
}

/// A match of stats, combat, navigation and abilities, with the casters of 500 health and a
/// body of half a meter that its crushers drive over, the type `tank`, of a body of 2 m, whose
/// crush selects enemies and runs `crush`, and the type `tree`, of no body, which topples and
/// lies a second.
fn crush_match() -> Match {
    let declared = [
        Capability::Stats,
        Capability::Combat,
        Capability::Navigation,
        Capability::Abilities,
    ];
    let mut game = Match::builder(&declared).players(2).build();
    Units::name_kinds(&mut game, &["true"], &["health", "mana", "rage"], &["gold"]);
    Abilities::load_types(&mut game);
    Abilities::load_stats(&mut game);
    let crush = crush_action(&mut game);
    let tank = Units::load_type(&mut game, TypeScope::Mode, "tank", &UnitTypeCore::default());
    let spec = CrushSpec {
        crushes: Filter::of_match(&game, "enemies"),
        action: crush,
    };
    Units::give_type(&mut game, tank, spec);
    let tree = Units::load_type(&mut game, TypeScope::Mode, "tree", &UnitTypeCore::default());
    Units::give_type(
        &mut game,
        tree,
        ToppleData {
            keep_ms: 1000,
            sideways: false,
        },
    );
    game
}

/// A tank of team 0 at (`x`, `z`) walking a meter a tick to (`to`, `z`), or with nowhere to go.
fn tank(game: &mut Match, (x, z): (i16, i16), to: Option<i16>) -> StableId {
    let tank = Units::type_named(game, "tank").unwrap();
    Navigation::walker_of(tank, (x, 0, z))
        .body(BodyForm::new(
            BodyShape::circle(Num::int(2)).unwrap(),
            Layer::FIRST,
        ))
        .walks(Num::ONE, to.map(|x| Vec3::from((x, 0, z))))
        .place(game)
}

/// A caster of `team` standing at (`x`, `z`), a walker with nowhere to go.
fn soldier(game: &mut Match, team: u8, (x, z): (i16, i16)) -> StableId {
    let caster = Units::type_named(game, "caster").unwrap();
    Navigation::walker_of(caster, (x, 0, z))
        .team(Team::new(team))
        .circle(Num::HALF)
        .walks(Num::QUARTER, None)
        .place(game)
}

/// A caster of `team` standing at (`x`, `z`) with a body of half a meter that cannot walk: a
/// static body.
fn post(game: &mut Match, team: u8, (x, z): (i16, i16)) -> StableId {
    let caster = Units::type_named(game, "caster").unwrap();
    let body = BodyForm::new(BodyShape::circle(Num::HALF).unwrap(), Layer::FIRST);
    Spawn::of(caster, (x, 0, z))
        .team(Team::new(team))
        .parts(body.at(Num::ZERO))
        .place(game)
}

#[test]
fn a_crusher_drives_through_an_enemy_and_crushes_it_while_its_center_lies_ahead_within_its_body() {
    let mut game = crush_match();
    // A tank of 2 m walking a meter a tick along x through an enemy standing at x = 6: the
    // bodies touch at x = 3.5, where it drives on, as its crush passes through the enemy; the
    // enemy's center lies within its body, at most 2 m off, and ahead of it, after ticks 4, 2 m
    // off, and 5, 1 m off, and a crush runs in each, 2 of damage of its 500; after tick 6 it lies
    // beside, a dot of 0, and behind from tick 7. After 10 ticks the tank stands at x = 10, and
    // the enemy where it stood.
    let crusher = tank(&mut game, (0, 0), Some(20));
    let enemy = soldier(&mut game, 1, (6, 0));
    // A tank driving at a soldier of its own team at z = 20 is braked to touch it at x = 3.5,
    // and crushes nothing.
    let stopped = tank(&mut game, (0, 20), Some(20));
    let friend = soldier(&mut game, 0, (6, 20));
    // A tank that stands at z = 40 crushes nothing of an enemy whose center lies 1 m ahead
    // within its body: the two part.
    let standing = tank(&mut game, (0, 40), None);
    let touched = soldier(&mut game, 1, (1, 40));
    // A static body of the enemy at z = 60, which cannot walk, it drives through and crushes
    // alike, as Zero Hour's crusher overlaps a wall it outranks; one of its own team at z = 80
    // parts it, to touch at x = 3.5.
    let through = tank(&mut game, (0, 60), Some(20));
    let wall = post(&mut game, 1, (6, 60));
    let walled = tank(&mut game, (0, 80), Some(20));
    let own = post(&mut game, 0, (6, 80));
    // A tank at z = 100 drives over two enemies at x = 6, a meter to each side, and one at
    // x = 8: after tick k it stands at x = k, the two √((6 − k)² + 1) off and the third |8 − k|,
    // each overlapped below 2.5 m.
    let over = tank(&mut game, (0, 100), Some(20));
    let [left, right, far] = [(6, 99), (6, 101), (8, 100)].map(|at| soldier(&mut game, 1, at));
    // Each tick's units each tank drives over (04-capabilities/navigation.md, A crusher's overlap is a part).
    let mut driven = Vec::new();
    for _ in 0..10 {
        game.steps(1);
        let of = |tank: StableId| game.part::<DrivenOver>(tank).0;
        driven.push([crusher, stopped, standing, through, over].map(of));
    }
    let at = |game: &Match, id: StableId| game.part::<Position>(id).get();
    assert_eq!(at(&game, crusher), Vec3::from((10, 0, 0)));
    assert_eq!(at(&game, enemy), Vec3::from((6, 0, 0)));
    assert_eq!(Stats::health(&game, enemy), 498);
    assert_eq!(
        at(&game, stopped),
        Vec3::new(Num::int(3) + Num::HALF, Num::ZERO, Num::int(20))
    );
    assert_eq!(at(&game, friend), Vec3::from((6, 0, 20)));
    assert_eq!(Stats::health(&game, friend), 500);
    assert_eq!(Stats::health(&game, touched), 500);
    let parted = at(&game, touched).within_ground(at(&game, standing), Num::int(2));
    assert!(!parted, "its center left the tank's body");
    assert_eq!(at(&game, through), Vec3::from((10, 0, 60)));
    assert_eq!(at(&game, wall), Vec3::from((6, 0, 60)));
    assert_eq!(Stats::health(&game, wall), 498);
    assert_eq!(
        at(&game, walled),
        Vec3::new(Num::int(3) + Num::HALF, Num::ZERO, Num::int(80))
    );
    assert_eq!(Stats::health(&game, own), 500);
    // The first tank drives over the enemy after ticks 4 to 8, at most 2 m off, and over nothing
    // 3 m off, after tick 9; the braked and the standing tanks over none, whatever they touch;
    // the tank that drives through the wall over it alike. Of several, the nearest: the two side
    // by side, as near as each other, the first placed, of the lower stable id, after ticks 4 to
    // 6, 5, 2 and 1 squared off, against the third's 16, 9 and 4; the third from tick 7, 1, 0, 1
    // and 4 squared off against the two's 2, 5, 10 and 17.
    let pass = |unit, from: usize, to: usize| -> Vec<Option<StableId>> {
        (1..=10)
            .map(|tick| (from..=to).contains(&tick).then_some(unit))
            .collect()
    };
    let column =
        |tank: usize| -> Vec<Option<StableId>> { driven.iter().map(|ticks| ticks[tank]).collect() };
    assert_eq!(column(0), pass(enemy, 4, 8));
    assert_eq!(column(1), [None; 10]);
    assert_eq!(column(2), [None; 10]);
    assert_eq!(column(3), pass(wall, 4, 8));
    let nearest: Vec<_> = (1..=10)
        .map(|tick| match tick {
            4..=6 => Some(left),
            7..=10 => Some(far),
            _ => None,
        })
        .collect();
    assert_eq!(column(4), nearest);
    assert!(left < right, "the first placed holds the lower stable id");
}

#[test]
fn a_crusher_fells_a_unit_that_topples_away_from_it_once_and_it_lies_its_time() {
    let mut game = crush_match();
    // A tank walking a meter a tick along x toward an enemy tree at x = 6, which has no body, so
    // it drives on: the tree's center lies 2 m ahead of it after its 4th step, within its body,
    // where it fells the tree, which falls along +x, away from it. Its 5th and 6th steps reach
    // the felled tree again, and fell it no more.
    // Two tanks walking at each other along z = 20, from x = 0 and x = 12, reach a tree at x = 6
    // in one tick, their centers 2 m from it, and the first by stable id fells it, along +x; a
    // tree of the tanks' team at z = 40, which their crush refuses, stands.
    let tree = Units::type_named(&game, "tree").unwrap();
    let crusher = tank(&mut game, (0, 0), Some(20));
    let felled = Spawn::of(tree, (6, 0, 0))
        .team(Team::new(1))
        .place(&mut game);
    tank(&mut game, (0, 20), Some(20));
    tank(&mut game, (12, 20), Some(-20));
    let between = Spawn::of(tree, (6, 0, 20))
        .team(Team::new(1))
        .place(&mut game);
    tank(&mut game, (0, 40), Some(20));
    let friend = Spawn::of(tree, (6, 0, 40)).place(&mut game);
    game.steps(3);
    assert_eq!(game.try_part::<Toppled>(felled), None);
    let at = game.now();
    game.steps(3);
    let away = Facing::of(Num::ZERO);
    let step = MoveStep::new(Num::ONE).unwrap();
    assert_eq!(*game.part::<Toppled>(felled), Toppled { away, step, at });
    assert_eq!(*game.part::<Toppled>(between), Toppled { away, step, at });
    assert_eq!(game.try_part::<Toppled>(friend), None);
    assert_eq!(game.part::<Position>(crusher).get(), Vec3::from((6, 0, 0)));
    // It lies 1,000 ms, a second's ticks at the match's rate, past the most a frame runs: its
    // life ends that many ticks after its fall, at the end of the tick before, and it goes then.
    let second = Ticks::new(NonZeroU64::from(game.resource::<MatchRate>().hz()).get());
    assert!(second > SimTick::FRAME_MOST);
    let ends = at.after(second);
    assert_eq!(*game.part::<Lifespan>(felled), Lifespan::until(ends));
    let left = ends.get() - game.now().get();
    game.steps(left - 1);
    assert!(game.entity_of(felled).is_some());
    game.step();
    assert!(game.entity_of(felled).is_none());
}

#[test]
fn a_crusher_crushes_once_its_walkers_stood_on_their_decks() {
    // A mode of a deck layer, which orders its walkers' decks before the crushes; a schedule
    // that left the two unordered fails to build. The tank crushes the enemy as on a map of
    // none, 2 of its 500, on a grid of 1 m cells round them.
    let mut game = crush_match();
    game.insert_resource(DeckBook {
        layer: Some(DeckLayer {
            layer: AIR,
            over: Layer::FIRST,
            clearance: Num::int(10),
            decks: Vec::new(),
        }),
    });
    let walkers = [Num::int(2), Num::HALF].map(ground);
    Navigation::load_open_pathing(&mut game, Num::ONE, [-5, -5], [25, 5], walkers);
    let crusher = tank(&mut game, (0, 0), Some(20));
    let enemy = soldier(&mut game, 1, (6, 0));
    game.steps(10);
    assert_eq!(Stats::health(&game, enemy), 498);
    let at = game.part::<Position>(crusher).get();
    assert_eq!(at, Vec3::from((10, 0, 0)));
}

#[test]
fn a_crusher_routes_and_drives_through_a_trampled_body_that_walls_every_other_walker() {
    // Over 1 m cells from (−5, −5) to (25, 25), a trampled box of team 1, 2 by 20 m, stands
    // across x = 9 to 11 from z = 0 to 20. A tank of 2 m, a crusher and so a trampler, and a
    // truck of 2 m of no crush, each walk a meter a tick from (0, 10) to (20, 10), each on a
    // match of its own (04-capabilities/navigation.md, A type's static body may be trampled).
    let fence_body = BodyForm::new(
        BodyShape::box_sized([Num::int(2), Num::int(20)]).unwrap(),
        Layer::FIRST,
    );
    let trampler = Walker {
        tramples: true,
        ..ground(Num::int(2))
    };
    let walker = ground(Num::int(2));
    let fenced = |crushes: bool| {
        let mut game = crush_match();
        let kind = if crushes { "tank" } else { "truck" };
        let unit_type = Units::type_named(&game, kind).unwrap_or_else(|| {
            Units::load_type(&mut game, TypeScope::Mode, kind, &UnitTypeCore::default())
        });
        if crushes {
            Units::give_type(&mut game, unit_type, Trampler);
        }
        let fence = Units::load_type(
            &mut game,
            TypeScope::Mode,
            "fence",
            &UnitTypeCore::default(),
        );
        Units::give_type(&mut game, fence, Trampled);
        Navigation::load_open_pathing(&mut game, Num::ONE, [-5, -5], [25, 25], [walker, trampler]);
        let fence = Spawn::of(fence, (10, 0, 10))
            .team(Team::new(1))
            .parts((fence_body.at(Num::ZERO), Trampled))
            .place(&mut game);
        let mover = Navigation::walker_of(unit_type, (0, 0, 10))
            .body(BodyForm::new(
                BodyShape::circle(Num::int(2)).unwrap(),
                Layer::FIRST,
            ))
            .walks(Num::ONE, Some(Vec3::from((20, 0, 10))))
            .place(&mut game);
        (game, fence, mover)
    };
    // The grid holds the fence's middle cell, column 15 and row 15 of 30, closed to the walker
    // and open to the trampler, whose clearance it does not mark.
    let (mut game, fence, tank) = fenced(true);
    assert!(game.try_part::<Trampler>(tank).is_some());
    let middle = 15 * 30 + 15;
    game.step();
    assert!(!Navigation::cell_open(&game, walker, middle));
    assert!(Navigation::cell_open(&game, trampler, middle));
    // The tank's route is the line to its goal, which it walks through the fence, never parted
    // from it, and arrives in its 20th tick, the fence where it stood.
    assert_eq!(Navigation::ahead(&game, tank), [Vec3::from((20, 0, 10))]);
    let mut steps = 1;
    while game.part::<Destination>(tank).get().is_some() {
        assert_eq!(game.part::<Position>(tank).get().z, Num::int(10));
        game.step();
        steps += 1;
    }
    assert_eq!(steps, 20);
    assert_eq!(game.part::<Position>(tank).get(), Vec3::from((20, 0, 10)));
    assert_eq!(game.part::<Position>(fence).get(), Vec3::from((10, 0, 10)));
    // A tank that stands in the fence stays there: no collision parts it from a body it tramples.
    let (mut game, _, standing) = fenced(true);
    *game.part_mut::<Position>(standing) = Position::from(Vec3::from((10, 0, 10)));
    *game.part_mut::<Destination>(standing) = Destination::to(None);
    game.steps(3);
    assert_eq!(
        game.part::<Position>(standing).get(),
        Vec3::from((10, 0, 10))
    );
    // The truck's route goes round the fence's end: more than one waypoint, and never within
    // its body's 2 m of the fence's box along the way.
    let (mut game, _, truck) = fenced(false);
    game.step();
    assert!(Navigation::ahead(&game, truck).len() > 1);
    for _ in 0..60 {
        let at = game.part::<Position>(truck).get();
        let inside_x = Num::int(7) < at.x && at.x < Num::int(13);
        let inside_z = Num::int(-2) < at.z && at.z < Num::int(22);
        assert!(!(inside_x && inside_z), "{at:?}");
        game.step();
    }
    assert_eq!(game.part::<Destination>(truck).get(), None);
}

#[test]
fn a_crusher_fells_a_body_it_touches_which_leaves_the_static_bodies_and_falls_to_its_side() {
    // Over 1 m cells from (−5, −5) to (25, 25), a trampled box of team 1, 20 by 2 m, faces x at
    // (10, 10), its line from x = 0 to 20 at z = 9 to 11, and topples to its sides. A tank of 2 m,
    // a trampler, walks a meter a tick from (18, 0) to (18, 20), across the line 2 m from its end,
    // where the box's center lies 8 m off, beyond its body: the two bodies overlap once it passes z
    // = 7, after its 8th step, where it fells the box, which falls to the nearer of its sides, its
    // facing turned to 270°, +z, away from the tank, not the way from the tank to the box's center,
    // about 194° (04-capabilities/navigation.md, A topple of a body starts at its touch;
    // 04-capabilities/navigation.md, A topple may fall to its sides). A box that topples any way
    // falls the way from the tank.
    let fence_body = BodyForm::new(
        BodyShape::box_sized([Num::int(20), Num::int(2)]).unwrap(),
        Layer::FIRST,
    );
    let walker = ground(Num::int(2));
    let trampler = Walker {
        tramples: true,
        ..walker
    };
    let felled = |sideways: bool| {
        let mut game = crush_match();
        let tank = Units::type_named(&game, "tank").unwrap();
        Units::give_type(&mut game, tank, Trampler);
        let fence = Units::load_type(
            &mut game,
            TypeScope::Mode,
            "fence",
            &UnitTypeCore::default(),
        );
        Units::give_type(&mut game, fence, Trampled);
        let topple = ToppleData {
            keep_ms: 1000,
            sideways,
        };
        Units::give_type(&mut game, fence, topple);
        Navigation::load_open_pathing(&mut game, Num::ONE, [-5, -5], [25, 25], [walker, trampler]);
        let fence = Spawn::of(fence, (10, 0, 10))
            .team(Team::new(1))
            .parts((fence_body.at(Num::ZERO), Trampled))
            .place(&mut game);
        let crusher = Navigation::walker_of(tank, (18, 0, 0))
            .body(BodyForm::new(
                BodyShape::circle(Num::int(2)).unwrap(),
                Layer::FIRST,
            ))
            .walks(Num::ONE, Some(Vec3::from((18, 0, 20))))
            .place(&mut game);
        (game, fence, crusher)
    };
    let (mut game, fence, crusher) = felled(true);
    // The box's middle cell, column 15 and row 15 of 30, is closed to a walker while it stands,
    // and open once it falls, in the tick it was felled.
    let middle = 15 * 30 + 15;
    game.steps(7);
    assert_eq!(game.try_part::<Toppled>(fence), None);
    assert!(!Navigation::cell_open(&game, walker, middle));
    let at = game.now();
    game.step();
    let step = MoveStep::new(Num::ONE).unwrap();
    let side = Toppled {
        away: Facing::of(Num::int(270)),
        step,
        at,
    };
    assert_eq!(*game.part::<Toppled>(fence), side);
    assert!(Navigation::cell_open(&game, walker, middle));
    assert_eq!(game.part::<Position>(crusher).get(), Vec3::from((18, 0, 8)));
    let (mut game, fence, _) = felled(false);
    game.steps(8);
    let away = Facing::along([Num::int(-8), Num::int(2)]).unwrap();
    assert_eq!(game.part::<Toppled>(fence).away, away);
    assert!(away.apart(Facing::of(Num::int(194))) < Num::ONE);
}
