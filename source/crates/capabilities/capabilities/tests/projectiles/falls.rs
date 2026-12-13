use bevy_ecs::entity::Entity;
use campfire_abilities::Abilities;
use campfire_actions::{ActionData, Targeting};
use campfire_capabilities::Match;
use campfire_capabilities::internals::AbilitiesFixtures;
use campfire_combat::internals::Armed;
use campfire_combat::{DeathActionData, DeathActions};
use campfire_common::DeclaredName;
use campfire_math::{Num, Vec3};
use campfire_projectiles::*;
use campfire_sim::internals::SimWorldInternals;
use campfire_sim::{SimComponent, SimWorld, StableId};
use campfire_stats::Stats;
use campfire_units::internals::Spawn;
use campfire_units::{BodyForm, BodyShape, Deaths, Layer, UnitTypeCore, Units};
use campfire_values::{Team, TypeScope, UnitType};

use crate::projectiles::{target, volley_match};

/// A match of a bomb that falls as `fall` says, toward 30 m/s, 1 m a tick at the tests' 30 ticks
/// a second, hitting `hits`; a source of team 0 far off, and an enemy 2 m tall, of a circle of
/// 1 m about `under`, which the bomb aims at. It stands 5 m over the origin in the next tick, and
/// falls from the one after.
fn drop(fall: FreeFallData, hits: ProjectileHits, under: (i32, i32, i32)) -> (Match, StableId) {
    let (mut game, bomb) = bombs(fall, hits);
    let enemy = fire(&mut game, bomb, under);
    (game, enemy)
}

/// A match of the bomb type `drop` fires, which falls as `fall` says and hits `hits`.
fn bombs(fall: FreeFallData, hits: ProjectileHits) -> (Match, UnitType) {
    let mut game = volley_match();
    let bomb = Units::load_type(&mut game, TypeScope::Mode, "bomb", &UnitTypeCore::default());
    let data = ProjectileData::flying_as(Num::int(30), ProjectileFlightData::Fall(fall));
    Projectiles::load_type(&mut game, bomb, &data.hitting(hits));
    (game, bomb)
}

/// Fires a bomb of `bomb` at the enemy about `under`, as `drop` does; the enemy.
fn fire(game: &mut Match, bomb: UnitType, under: (i32, i32, i32)) -> StableId {
    let tall = target().load(game);
    let body = BodyShape::circle(Num::ONE)
        .unwrap()
        .raised(Num::int(2))
        .unwrap();
    Units::give_type(game, tall, BodyForm::new(body, Layer::FIRST));
    let source = Spawn::of(tall, (40, 0, 0)).place(game);
    let enemy = Spawn::of(tall, under).team(Team::new(1)).place(game);
    Projectiles::fire_aimed(game, source, bomb, Vec3::from((0, 5, 0)), enemy);
    enemy
}

/// The heights of the one bomb of `game` over `ticks` ticks after the tick it launches, none once
/// it ended.
fn heights(game: &mut Match, ticks: usize) -> Vec<Option<Num>> {
    game.step();
    assert_eq!(Projectiles::projectiles(game), [Vec3::from((0, 5, 0))]);
    (0..ticks)
        .map(|_| {
            game.step();
            let bombs = Projectiles::projectiles(game);
            assert!(bombs.len() <= 1, "one bomb");
            bombs.first().map(|at| {
                assert_eq!(
                    (at.x, at.z),
                    (Num::ZERO, Num::ZERO),
                    "a bomb falls straight down"
                );
                at.y
            })
        })
        .collect()
}

#[test]
fn a_bomb_falls_toward_its_speed_and_ends_below_its_height_on_the_ground_or_on_a_unit() {
    // It keeps ½ of its speed a tick and gains ½ m a tick, so it falls ½, 1¼, 2⅛, 3 1⁄16 and
    // 4 1⁄32 m in its first 5 ticks (`FallSpec::drop`), from 5 m to 4.5, 3.75, 2.875, 1.9375
    // and 0.96875 m, and in its sixth 6 1⁄64 m, below the ground.
    let fallen = ["4.5", "3.75", "2.875", "1.9375", "0.96875"].map(|text| text.parse().unwrap());
    let some = |heights: &[Num]| heights.iter().copied().map(Some).collect::<Vec<_>>();
    // Aimed at an enemy far off, of no hit, it ends below 1 m, in its fifth tick, and strikes
    // nothing.
    let at_one = FreeFallData::new(Num::int(450), Num::ONE).unwrap();
    let (mut game, enemy) = drop(at_one, ProjectileHits::Nothing, (10, 0, 0));
    let mut want = some(&fallen[..4]);
    want.push(None);
    assert_eq!(heights(&mut game, 5), want);
    assert_eq!(Stats::health(&game, enemy), 100);
    // A restored fall's state holds on a falling projectile, of any count of ticks, whose drop
    // past what its flight reaches ends it, and the state of another flight does not.
    let (mut game, _) = drop(at_one, ProjectileHits::Nothing, (10, 0, 0));
    game.step();
    let (entity, _) = game
        .query::<(Entity, &FlightState)>()
        .single(&game)
        .unwrap();
    let restored = [
        FlightState::Fall(FallState { steps: u32::MAX }),
        FlightState::Line(LineState::default()),
    ];
    assert_eq!(
        restored.map(|state| state.check(&game, entity)),
        [true, false]
    );
    *game.get_mut::<FlightState>(entity).unwrap() = restored[0];
    game.step();
    assert_eq!(Projectiles::projectiles(&game), []);
    // A bomb of life dies at its end in its fifth tick, with no killer, as `HeightDieUpdate` kills
    // it, and stands dead where its last step put it, flying no more, until its decay.
    let (mut game, bomb) = bombs(at_one, ProjectileHits::Nothing);
    Armed::unarmed(Num::int(10)).give(&mut game, bomb);
    fire(&mut game, bomb, (10, 0, 0));
    game.steps(5);
    let ended = Vec3::new(Num::ZERO, fallen[4], Num::ZERO);
    let died = |game: &Match| {
        let deaths = game.resource::<Deaths>().iter();
        deaths.map(|death| death.killer).collect::<Vec<_>>()
    };
    assert_eq!(died(&game), []);
    game.step();
    assert_eq!(died(&game), [None]);
    assert_eq!(Projectiles::projectiles(&game), [ended]);
    game.step();
    assert_eq!(Projectiles::projectiles(&game), [ended]);
    // A bomb of life whose death action delivers a fall, of no aim, launches it where it died,
    // as the tick it dies ends, and the fall goes from there to the ground under it, ½ m in the
    // next tick, then 1¼ m, past the ground, where it ends, as a `CreateObjectDie` makes its
    // gas `LIKE_EXISTING` and the gas falls.
    let (mut game, bomb) = bombs(at_one, ProjectileHits::Nothing);
    Armed::unarmed(Num::int(10)).give(&mut game, bomb);
    let gas = Units::load_type(&mut game, TypeScope::Mode, "gas", &UnitTypeCore::default());
    let at_ground = FreeFallData::new(Num::int(450), Num::ZERO).unwrap();
    let data = ProjectileData::flying_as(Num::int(30), ProjectileFlightData::Fall(at_ground));
    Projectiles::load_type(&mut game, gas, &data.hitting(ProjectileHits::Nothing));
    let burst = ActionData {
        delivery: Some(Box::new(ProjectileDeliveryData::one(
            DeclaredName::new("gas").unwrap(),
        ))),
        ..ActionData::of(Targeting::None, DeathActionData::default())
    };
    let burst = Abilities::load_weapon(&mut game, "burst", &burst);
    DeathActions::give(&mut game, bomb, &[burst]);
    fire(&mut game, bomb, (10, 0, 0));
    game.steps(6);
    assert_eq!(died(&game), [None]);
    assert_eq!(Projectiles::projectiles(&game), [ended, ended]);
    game.step();
    let half: Num = "0.5".parse().unwrap();
    let falling = Vec3::new(Num::ZERO, fallen[4] - half, Num::ZERO);
    assert_eq!(Projectiles::projectiles(&game), [ended, falling]);
    game.step();
    assert_eq!(Projectiles::projectiles(&game), [ended]);
    // Of an end at the ground, it ends there, held at 0, in its sixth.
    let at_ground = FreeFallData::new(Num::int(450), Num::ZERO).unwrap();
    let (mut game, _) = drop(at_ground, ProjectileHits::Nothing, (10, 0, 0));
    let mut want = some(&fallen);
    want.push(None);
    assert_eq!(heights(&mut game, 6), want);
    // Over the edge of the enemy it aims at, 2 m tall about (1, 0, 0), it meets it at 1.9375 m
    // in its fourth tick, and strikes it for its 10, as it would any enemy its hits select.
    let (mut game, enemy) = drop(at_one, ProjectileHits::Nothing, (1, 0, 0));
    let mut want = some(&fallen[..3]);
    want.push(None);
    assert_eq!(heights(&mut game, 4), want);
    assert_eq!(Stats::health(&game, enemy), 90);
}
