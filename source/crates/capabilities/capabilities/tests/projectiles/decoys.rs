//! A target's decoys and the missiles they draw (04-capabilities/actions.md, A type may
//! throw decoys).

use campfire_codec::Toml;
use campfire_combat::Combat;
use campfire_combat::OnDeath;
use campfire_combat::internals::Armed;
use campfire_math::{Num, Vec3};
use campfire_projectiles::*;
use campfire_sim::{Position, SimWorld, StableId};
use campfire_stats::Stats;
use campfire_units::internals::Spawn;
use campfire_units::{BodyForm, BodyShape, Layer, UnitTypeCore, Units};
use campfire_values::{Team, TypeScope, UnitType};

use crate::projectiles::{target, volley_match};

/// What a case saw: its target's health once its missile ended, the unit it tracked 3 ticks after
/// its launch, how many decoys stood 1, 10, 13, 19 and 22 ticks after its launch, and whether
/// its target had thrown any it holds no more 22 ticks after.
#[derive(Debug, PartialEq, Eq)]
struct Seen {
    health: i64,
    tracked: Tracked,
    standing: [usize; 5],
    spent: bool,
}

/// The unit a missile tracked: its target, or a decoy by its index among those thrown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tracked {
    Target,
    Decoy(usize),
}

/// A missile of 30 m/s, 1 m a tick, steered 45° a tick, at a target of a body of 1 m 10 m off,
/// whose type throws decoys of `keys` over 2 a volley, 2 volleys 300 ms, 9 ticks, apart, each
/// living 400 ms, 12 ticks, drawing a projectile 100 ms, 3 ticks, after its launch.
fn case(keys: &str) -> Seen {
    let text = format!(
        "unit = \"decoy\"\nlife_ms = 400\nvolley = 2\nvolleys = 2\nevery_ms = 300\ndelay_ms = \
         100\n{keys}"
    );
    let data = Toml::parse::<DecoysData>(&text).unwrap();
    let mut game = volley_match();
    let missile = Units::load_type(
        &mut game,
        TypeScope::Mode,
        "missile",
        &UnitTypeCore::default(),
    );
    let steer = SteerData::builder(SteerTurn::Rate(Num::int(1350)))
        .fuel_ms(10_000)
        .build()
        .unwrap();
    let flight = ProjectileFlightData::Steered(steer);
    Projectiles::load_type(
        &mut game,
        missile,
        &ProjectileData::flying_as(Num::int(30), flight),
    );
    let shooter = Armed::melee(Num::int(100), Num::int(20), 2, 300, Num::int(30))
        .ranged(missile)
        .on_death(OnDeath::Stay)
        .load(&mut game);
    let [jet, decoy] = [(); 2].map(|()| target().load(&mut game));
    let body = BodyForm::new(BodyShape::circle(Num::ONE).unwrap(), Layer::FIRST);
    Units::give_type(&mut game, jet, body);
    Projectiles::give_decoys(&mut game, jet, decoy, &data);
    let shooter = Spawn::of(shooter, (0, 0, 0)).place(&mut game);
    let target = Spawn::of(jet, (10, 0, 0))
        .team(Team::new(1))
        .place(&mut game);
    Combat::attack(&mut game, shooter, target);
    let mut ticks = 0;
    while Projectiles::projectiles(&game).is_empty() {
        game.step();
        ticks += 1;
        assert!(ticks < 20, "no missile launched");
    }
    let mut standing = [0; 5];
    let mut tracked = Tracked::Target;
    let mut thrown = Vec::new();
    for tick in 1..=22 {
        game.step();
        let decoys = decoys(&mut game, decoy);
        for &(id, at) in &decoys {
            // Each decoy stands where its thrower stood.
            assert_eq!(at, Vec3::new(Num::int(10), Num::ZERO, Num::ZERO));
            if !thrown.contains(&id) {
                thrown.push(id);
            }
        }
        if let Some(at) = [1, 10, 13, 19, 22].iter().position(|&at| at == tick) {
            standing[at] = decoys.len();
        }
        if tick == 3 {
            let flight = game.query::<&Projectile>().single(&game).unwrap().flight();
            let aimed = match flight {
                Flight::Steered { aimed, .. } => aimed.unwrap(),
                flight => panic!("a steered flight, not {flight:?}"),
            };
            tracked = if aimed == target {
                Tracked::Target
            } else {
                let at = thrown.iter().position(|&id| id == aimed);
                Tracked::Decoy(at.expect("a decoy thrown"))
            };
        }
    }
    assert!(
        Projectiles::projectiles(&game).is_empty(),
        "the missile ended"
    );
    let jet = game.entity_of(target).unwrap();
    Seen {
        health: Stats::health(&game, target),
        tracked,
        standing,
        spent: game.get::<Decoys>(jet).unwrap().spent(),
    }
}

/// The decoys of `game` of the type `decoy`, by stable id, each where it stands.
fn decoys(game: &mut campfire_capabilities::Match, decoy: UnitType) -> Vec<(StableId, Vec3)> {
    let mut decoys: Vec<_> = game
        .query::<(&StableId, &UnitType, &Position)>()
        .iter(game)
        .filter(|&(_, &unit_type, _)| unit_type == decoy)
        .map(|(&id, _, at)| (id, at.get()))
        .collect();
    decoys.sort_unstable_by_key(|&(id, _)| id);
    decoys
}

#[test]
fn a_missile_its_targets_decoys_draw_turns_harmless_to_the_nearest_of_their_last_volley() {
    // Every missile is drawn, so the first launch throws a volley of 2 the next tick, another 9
    // ticks after, at 10, and no more of its 4; each lives 12 ticks, the first volley's to 13,
    // the second's to 22. The missile turns 3 ticks after its launch to the first decoy, the
    // lowest id of the two as near, and strikes nothing.
    let drawn = Seen {
        health: 100,
        tracked: Tracked::Decoy(0),
        standing: [2, 4, 2, 2, 0],
        spent: true,
    };
    assert_eq!(case("chance = \"1\"\nfools = \"all:projectile\""), drawn);
    // A reload of 200 ms, 6 ticks, refills them 6 ticks after the last volley, at 16, and one of
    // 400 ms, 12 ticks, at 22, the last tick seen; one of 433 ms, 13 ticks, after it.
    let reload = |ms: u32| {
        case(&format!(
            "chance = \"1\"\nfools = \"all:projectile\"\nreload_ms = {ms}"
        ))
    };
    let reloaded = Seen {
        spent: false,
        ..drawn
    };
    assert_eq!(reload(200), reloaded);
    assert_eq!(reload(400), reloaded);
    assert_eq!(reload(433), drawn);
    // A chance of none draws no missile: none turns, no volley comes, and the missile takes 30.
    let struck = Seen {
        health: 70,
        tracked: Tracked::Target,
        standing: [0; 5],
        spent: false,
    };
    assert_eq!(case("chance = \"0\"\nfools = \"all:projectile\""), struck);
    // Nor does a `fools` that selects no missile, nor a `when` its target's tags fail.
    assert_eq!(case("chance = \"1\"\nfools = \"all:!projectile\""), struck);
    let when = "chance = \"1\"\nfools = \"all:projectile\"\nwhen = \"all:projectile\"";
    assert_eq!(case(when), struck);
    // A `throw_when` its target's tags fail throws no volley, but the missile it drew still turns
    // harmless, on at its target, as no decoy lives to draw it.
    let unthrown = "chance = \"1\"\nfools = \"all:projectile\"\nthrow_when = \"all:projectile\"";
    let harmless = Seen {
        health: 100,
        tracked: Tracked::Target,
        standing: [0; 5],
        spent: false,
    };
    assert_eq!(case(unthrown), harmless);
}
