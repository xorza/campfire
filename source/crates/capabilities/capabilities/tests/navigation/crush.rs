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
    CrushActionData, CrushSpec, DeckBook, DeckLayer, Navigation, ToppleData, Toppled,
};
use campfire_sim::internals::SimWorldInternals;
use campfire_sim::{Capability, MatchRate, Position, SimTick, SimWorld, StableId};
use campfire_stats::Stats;
use campfire_units::internals::Spawn;
use campfire_units::{BodyForm, BodyShape, Facing, Layer, Lifespan, MoveStep, UnitTypeCore, Units};
use campfire_values::{FilterData, PackageIndex, PackagePath, Team, TypeScope};

use super::{AIR, ground};

/// The crush's hook: the unit it drives over takes 1 of damage, so a test counts the crushes.
const CRUSH_SCRIPT: &str = r#"
fn on_resolve(ctx, crusher, crushed) {
    ctx.damage(crushed, "true", 1);
}
"#;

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
    let script = Units::compile_hooked(&mut game, CRUSH_SCRIPT).unwrap();
    let unit = || Targeting::Unit(vec![FilterData::parse("all").unwrap()]);
    let data = ActionData {
        keys: ActionKeys {
            script: Some(PackagePath::parse("crush.rhai").unwrap()),
            ..ActionData::of(unit(), CastData::default()).keys
        },
        section: Box::new(CrushActionData::default()),
        ..ActionData::of(unit(), CastData::default())
    };
    let crush = Actions::load(
        &mut game,
        PackageIndex::MODE,
        "crush",
        &data,
        Some(script),
        1,
    );
    let crush = crush.unwrap();
    let tank = Units::load_type(&mut game, TypeScope::Mode, "tank", &UnitTypeCore::default());
    let spec = CrushSpec {
        crushes: Filter::of_match(&game, "enemies"),
        action: crush,
    };
    Units::give_type(&mut game, tank, spec);
    let tree = Units::load_type(&mut game, TypeScope::Mode, "tree", &UnitTypeCore::default());
    Units::give_type(&mut game, tree, ToppleData { keep_ms: 1000 });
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
    game.steps(10);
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
