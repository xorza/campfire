use bevy_ecs::entity::Entity;
use campfire_capabilities::Match;
use campfire_math::{Num, Vec3};
use campfire_projectiles::*;
use campfire_sim::{SimComponent, SimWorld, StableId};
use campfire_stats::Stats;
use campfire_units::internals::Spawn;
use campfire_units::{BodyForm, BodyShape, Layer, UnitTypeCore, Units};
use campfire_values::{Team, TypeScope};

use crate::projectiles::{target, volley_match};

/// A match of a bomb that falls as `fall` says, toward 30 m/s, 1 m a tick at the tests' 30 ticks
/// a second, hitting `hits`; a source of team 0 far off, and an enemy 2 m tall, of a circle of
/// 1 m about `under`, which the bomb aims at. It stands 5 m over the origin in the next tick, and
/// falls from the one after.
fn drop(fall: FreeFallData, hits: ProjectileHits, under: (i32, i32, i32)) -> (Match, StableId) {
    let mut game = volley_match();
    let bomb = Units::load_type(&mut game, TypeScope::Mode, "bomb", &UnitTypeCore::default());
    let data = ProjectileData::flying_as(Num::int(30), ProjectileFlightData::Fall(fall));
    Projectiles::load_type(&mut game, bomb, &data.hitting(hits));
    let tall = target().load(&mut game);
    let body = BodyShape::circle(Num::ONE)
        .unwrap()
        .raised(Num::int(2))
        .unwrap();
    Units::give_type(&mut game, tall, BodyForm::new(body, Layer::FIRST));
    let source = Spawn::of(tall, (40, 0, 0)).place(&mut game);
    let enemy = Spawn::of(tall, under).team(Team::new(1)).place(&mut game);
    Projectiles::fire_aimed(&mut game, source, bomb, Vec3::from((0, 5, 0)), enemy);
    (game, enemy)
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
