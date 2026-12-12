//! A crusher that drives through and over the units its crush selects
//! (crush-and-topple.md, A type may crush; crush-and-topple.md, A crush is the crusher's action).

use std::sync::Arc;

use campfire_abilities::{Abilities, CastData};
use campfire_actions::{ActionData, ActionKeys, Actions, Targeting};
use campfire_capabilities::Match;
use campfire_capabilities::internals::*;
use campfire_math::{Num, Vec3};
use campfire_names::Filter;
use campfire_navigation::{CrushActionData, CrushSpec, Navigation};
use campfire_sim::internals::SimWorldInternals;
use campfire_sim::{Capability, Position, StableId};
use campfire_stats::Stats;
use campfire_units::{BodyForm, BodyShape, Layer, UnitTypeCore, Units};
use campfire_values::{FilterData, PackageIndex, PackagePath, Team, TypeScope};

/// The crush's hook: the unit it drives over takes 1 of damage, so a test counts the crushes.
const CRUSH_SCRIPT: &str = r#"
fn on_resolve(ctx, crusher, crushed) {
    ctx.damage(crushed, "true", 1);
}
"#;

/// A match of stats, combat, navigation and abilities, with the casters of 500 health and a
/// body of half a meter that its crushers drive over, and the type `tank`, of a body of 2 m,
/// whose crush selects enemies and runs `crush`.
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
    let unit = || Targeting::Unit(FilterData::parse("all").unwrap());
    let data = ActionData {
        keys: ActionKeys {
            script: Some(PackagePath::parse("crush.rhai").unwrap()),
            ..ActionData::of(unit(), CastData::default()).keys
        },
        section: Arc::new(CrushActionData::default()),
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
    game
}

/// A tank of team 0 at (0, `z`) walking a meter a tick to (`to`, `z`), or with nowhere to go.
fn tank(game: &mut Match, z: i16, to: Option<i16>) -> StableId {
    let tank = Units::type_named(game, "tank").unwrap();
    Navigation::walker_of(tank, (0, 0, z))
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

#[test]
fn a_crusher_drives_through_an_enemy_and_crushes_it_while_its_center_lies_ahead_within_its_body() {
    let mut game = crush_match();
    // A tank of 2 m walking a meter a tick along x through an enemy standing at x = 6: the
    // bodies touch at x = 3.5, where it drives on, as its crush passes through the enemy; the
    // enemy's center lies within its body, at most 2 m off, and ahead of it, after ticks 4, 2 m
    // off, and 5, 1 m off, and a crush runs in each, 2 of damage of its 500; after tick 6 it lies
    // beside, a dot of 0, and behind from tick 7. After 10 ticks the tank stands at x = 10, and
    // the enemy where it stood.
    let crusher = tank(&mut game, 0, Some(20));
    let enemy = soldier(&mut game, 1, (6, 0));
    // A tank driving at a soldier of its own team at z = 20 is braked to touch it at x = 3.5,
    // and crushes nothing.
    let stopped = tank(&mut game, 20, Some(20));
    let friend = soldier(&mut game, 0, (6, 20));
    // A tank that stands at z = 40 crushes nothing of an enemy whose center lies 1 m ahead
    // within its body: the two part.
    let standing = tank(&mut game, 40, None);
    let touched = soldier(&mut game, 1, (1, 40));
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
}
