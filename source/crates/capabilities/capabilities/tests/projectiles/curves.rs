use std::num::{NonZeroU16, NonZeroU64};
use std::sync::Arc;

use campfire_actions::ShotDamage;
use campfire_capabilities::internals::FilterFixtures;
use campfire_combat::{ClipRefill, ClipRule, PATTERN_STREAM, SCATTER_STREAM, Splash};
use campfire_common::Ticks;
use campfire_math::SinCos;
use campfire_names::Filter;
use campfire_units::{AimOffset, CellSplit, Facing, Ground, HeightGrid, MapSpace};
use campfire_values::{AnyOf, DamageKind, RelationSet};

use super::*;

/// A shell of `speed` m/s and `width`, on a curve whose inner points rise 4 m above its ends at a
/// quarter and three quarters of the way, its end following its target by `follow` m/s, its life
/// `life_ms`.
fn shell(speed: i64, width: Num, follow: i64, life_ms: Option<u32>) -> ProjectileData {
    let curve = CurveData::new(
        [Num::QUARTER, Num::int(4)],
        [Num::QUARTER * 3, Num::int(4)],
        Num::int(follow),
        life_ms,
    )
    .unwrap();
    ProjectileData::flying_as(Num::int(speed), ProjectileFlightData::Curve(curve)).wide(width)
}

/// The unit types of a shelling: shells of `data`, a shooter of them, and targets of a body of
/// 1 m, of no height, of `height` and 4 m tall.
#[derive(Debug, Clone, Copy)]
struct Shelling {
    shell: UnitType,
    shooter: UnitType,
    flat: UnitType,
    tall: UnitType,
    tower: UnitType,
}

impl Shelling {
    fn place(game: &mut Match, data: &ProjectileData, height: Num) -> Self {
        let shell = Units::load_type(game, TypeScope::Mode, "shell", &UnitTypeCore::default());
        Projectiles::load_type(game, shell, data);
        let shooter = shooter(shell).load(game);
        let [flat, tall, tower] = [(); 3].map(|()| target().load(game));
        let round = BodyShape::circle(Num::ONE).unwrap();
        let raised = |height| BodyForm::new(round.raised(height).unwrap(), Layer::FIRST);
        Units::give_type(game, flat, BodyForm::new(round, Layer::FIRST));
        Units::give_type(game, tall, raised(height));
        Units::give_type(game, tower, raised(Num::int(4)));
        Self {
            shell,
            shooter,
            flat,
            tall,
            tower,
        }
    }
}

/// The flight of the one projectile of `game`.
fn flight(game: &mut Match) -> Flight {
    let projectile = game.query::<&Projectile>().single(game).unwrap();
    projectile.flight()
}

/// The state of the one projectile of `game`.
fn state(game: &mut Match) -> FlightState {
    *game.query::<&FlightState>().single(game).unwrap()
}

#[test]
fn a_shell_stands_at_a_point_of_its_curve_each_tick_and_hits_its_target_at_the_last() {
    // 120 m/s, 4 m a tick. From the shooter at the origin to the target's center at (8, 0, 0),
    // its inner points are (2, 4, 0) and (6, 4, 0); its length, by the split rule, about 10.54,
    // so its points are ⌈10.54 ÷ 4⌉ = 3: the origin, the curve at t = ½, (4, 3, 0), and the end.
    let mut game = volley_match();
    let volley = Shelling::place(&mut game, &shell(120, Num::ZERO, 0, None), Num::ZERO);
    let shooter = Spawn::of(volley.shooter, (0, 0, 0)).place(&mut game);
    let target = Spawn::of(volley.flat, (8, 0, 0))
        .team(Team::new(1))
        .place(&mut game);
    Combat::attack(&mut game, shooter, target);
    // It fires in tick 2 and spawns at its first point; in tick 3 it stands there, and in tick 4
    // at the next, 5 m flown.
    game.steps(4);
    let curve = Flight::Curve {
        from: Vec3::ZERO,
        to: Vec3::from((8, 0, 0)),
        aimed: Some(target),
        points: 3,
    };
    assert_eq!(Projectiles::projectiles(&game), [Vec3::ZERO]);
    game.step();
    let end = Vec3::from((8, 0, 0));
    let flown = FlightState::Curve(CurveState {
        flown: Distance::new(Num::int(5)).unwrap(),
        steps: 2,
        end,
    });
    assert_eq!(flight(&mut game), curve);
    assert_eq!(state(&mut game), flown);
    assert_eq!(Projectiles::projectiles(&game), [Vec3::from((4, 3, 0))]);
    // In tick 5, at its last point, its sphere meets the target's body, which takes the hit.
    game.step();
    assert_eq!(Projectiles::projectiles(&game), []);
    assert_eq!(Stats::health(&game, target), 70);
}

#[test]
fn a_shells_end_follows_its_target_by_follow_a_tick_past_a_tenth_of_a_square_meter() {
    // 30 m/s, 1 m a tick. The target moves 2 m along z as the shell launches: in tick 3 its end
    // moves 1 m toward it, to (8, 0, 1), and in tick 4 to (8, 0, 2), where its curve's inner
    // points lie 0.5 and 1.5 m along z, so its middle is (4, 3, (1.5 + 4.5 + 2) ÷ 8 = 1); in tick 5
    // it hits the target there.
    let run = |follow: i64, moved: Num| {
        let mut game = volley_match();
        let volley = Shelling::place(&mut game, &shell(120, Num::ZERO, follow, None), Num::ZERO);
        let shooter = Spawn::of(volley.shooter, (0, 0, 0)).place(&mut game);
        let target = Spawn::of(volley.flat, (8, 0, 0))
            .team(Team::new(1))
            .place(&mut game);
        Combat::attack(&mut game, shooter, target);
        game.steps(3);
        put(&mut game, target, Vec3::new(Num::int(8), Num::ZERO, moved));
        (game, target)
    };
    let end = |game: &mut Match| {
        let FlightState::Curve(curve) = state(game) else {
            panic!("a curve's state");
        };
        curve.end
    };
    let (mut game, target) = run(30, Num::int(2));
    game.step();
    assert_eq!(end(&mut game), Vec3::from((8, 0, 1)));
    game.step();
    assert_eq!(end(&mut game), Vec3::from((8, 0, 2)));
    assert_eq!(Projectiles::projectiles(&game), [Vec3::from((4, 3, 1))]);
    game.step();
    assert_eq!(Stats::health(&game, target), 70);
    // With no `follow`, its end stays: in tick 5 it stands 1 m from the target's edge, and meets
    // nothing; in tick 6, past its last point, it ends there.
    let (mut game, target) = run(0, Num::int(2));
    game.steps(3);
    assert_eq!(Projectiles::projectiles(&game), [Vec3::from((8, 0, 0))]);
    game.step();
    assert_eq!(Projectiles::projectiles(&game), []);
    assert_eq!(Stats::health(&game, target), 100);
    // A target 0.3 m away, 0.09 m², is within a tenth of a square meter, and the end stays; one
    // 0.35 m away, 0.1225 m², is past it, and the end reaches it, within 1 m.
    let hundredths = |hundredths: i64| Num::from_int(hundredths).unwrap() / 100;
    let (mut game, _) = run(30, hundredths(30));
    game.step();
    assert_eq!(end(&mut game), Vec3::from((8, 0, 0)));
    let (mut game, _) = run(30, hundredths(35));
    game.step();
    let near = Vec3::new(Num::int(8), Num::ZERO, hundredths(35));
    assert_eq!(end(&mut game), near);
}

#[test]
fn a_shells_sphere_meets_the_lowest_id_it_selects_on_its_way_and_never_its_source() {
    // A shell 2 m wide hits hostiles and allies, by a filter each, from a shooter of a body 1 m
    // wide and 2 m tall, its center at (0, 1, 0), to the center of a target 2 m tall at (8, 1, 0):
    // its inner points rise to 5 m, and its middle is (4, (1 + 15 + 15 + 1) ÷ 8 = 4, 0).
    let filters = |names: &[&str]| {
        let filters = names.iter().map(|name| FilterData::parse(name).unwrap());
        shell(120, Num::int(2), 0, None).hitting(ProjectileHits::Units(
            AnyOf::new(filters.collect()).unwrap(),
        ))
    };
    let both = filters(&["hostiles", "allies"]);
    let fixture = |game: &mut Match, data: &ProjectileData| {
        let volley = Shelling::place(game, data, Num::int(2));
        let tall = BodyForm::new(
            BodyShape::circle(Num::ONE)
                .unwrap()
                .raised(Num::int(2))
                .unwrap(),
            Layer::FIRST,
        );
        Units::give_type(game, volley.shooter, tall);
        volley
    };
    // Two enemies 4 m tall beside its middle, 1.5 m either side along z: its sphere, 1 m wide, lies
    // 0.5 m from each, on the plane of their tops, and meets both. The lower id takes it, or, as
    // shots at it miss, the other, as it passes one it does not aim at (04-capabilities/combat.md,
    // A shot at an attacking jet aims behind it).
    let half = Num::HALF * 3;
    let meet = |offset: Option<AimOffset>| {
        let mut game = volley_match();
        let volley = fixture(&mut game, &both);
        let shooter = Spawn::of(volley.shooter, (0, 0, 0)).place(&mut game);
        let target = Spawn::of(volley.tall, (8, 0, 0))
            .team(Team::new(1))
            .place(&mut game);
        let [first, second] = [-half, half].map(|z| {
            Spawn::of(volley.tower, (Num::int(4), Num::ZERO, z))
                .team(Team::new(1))
                .place(&mut game)
        });
        if let Some(offset) = offset {
            game.insert_parts(first, offset);
        }
        Combat::attack(&mut game, shooter, target);
        game.steps(5);
        assert_eq!(Projectiles::projectiles(&game), []);
        [first, second, target, shooter].map(|id| Stats::health(&game, id))
    };
    assert_eq!(meet(None), [70, 100, 100, 100]);
    assert_eq!(meet(Some(AimOffset::along(Num::ZERO))), [100, 70, 100, 100]);
    // In tick 3, at its first point, the shooter's own center, it meets its source's body, which
    // it passes, and a friend's 1.5 m beside it, which its filter of allies hits; of hostiles
    // alone, it passes the friend and hits its target at its last point, in tick 5.
    let friendly_fire = |data: &ProjectileData| {
        let mut game = volley_match();
        let volley = fixture(&mut game, data);
        let shooter = Spawn::of(volley.shooter, (0, 0, 0)).place(&mut game);
        let target = Spawn::of(volley.tall, (8, 0, 0))
            .team(Team::new(1))
            .place(&mut game);
        let friend = Spawn::of(volley.tall, (half, Num::ZERO, Num::ZERO)).place(&mut game);
        Combat::attack(&mut game, shooter, target);
        game.steps(6);
        [friend, target, shooter].map(|id| Stats::health(&game, id))
    };
    assert_eq!(friendly_fire(&both), [70, 100, 100]);
    assert_eq!(friendly_fire(&filters(&["hostiles"])), [100, 70, 100]);
}

#[test]
fn a_shell_rises_over_the_highest_ground_on_its_way_and_ends_as_its_life_passes() {
    // A ground of samples 10 m apart, 2 m high but 5 m at (0, 10): the line from the origin to
    // (8, 0) crosses its one cell, whose highest is 5 m, while the ground under it is 2 m. The
    // shell's ends lie on the ground, 2 m up; its inner points rise to 5 + 4 = 9 m, so its middle
    // is (2 + 27 + 27 + 2) ÷ 8 = 7.25 m up, 5.25 m above the ground. At 180 m/s, 6 m a tick, its
    // length, between its chord 8 and twice its middle's rise, 2 · √(4² + 5.25²) ≈ 13.2, takes 3
    // points.
    let mut game = volley_match();
    let grid =
        HeightGrid::new([Num::ZERO; 2], Num::int(10), Num::ONE, 2, vec![2, 2, 5, 2]).unwrap();
    let ground = Ground::new(grid, CellSplit::ZeroTwo, None).unwrap();
    MapBook::amend(&mut game, |_, map| {
        map.space = Arc::new(MapSpace::Planar(ground));
    });
    let volley = Shelling::place(&mut game, &shell(180, Num::ZERO, 0, None), Num::ZERO);
    let shooter = Spawn::of(volley.shooter, (0, 0, 0)).place(&mut game);
    let target = Spawn::of(volley.flat, (8, 0, 0))
        .team(Team::new(1))
        .place(&mut game);
    Combat::attack(&mut game, shooter, target);
    game.steps(4);
    let Flight::Curve {
        from, to, points, ..
    } = flight(&mut game)
    else {
        panic!("a curve");
    };
    assert_eq!([from, to], [Vec3::from((0, 2, 0)), Vec3::from((8, 2, 0))]);
    assert_eq!(points, 3);
    let middle = Vec3::new(Num::int(4), Num::int(21) / 4, Num::ZERO);
    game.step();
    assert_eq!(Projectiles::projectiles(&game), [middle]);
    game.step();
    assert_eq!(Stats::health(&game, target), 70);

    // A life of 50 ms is 1.5 ticks at 30 Hz, 2: in tick 3 it stands at its first point, and in
    // tick 4, the second since its launch, it ends there.
    let mut game = volley_match();
    let volley = Shelling::place(&mut game, &shell(120, Num::ZERO, 0, Some(50)), Num::ZERO);
    let shooter = Spawn::of(volley.shooter, (0, 0, 0)).place(&mut game);
    let target = Spawn::of(volley.flat, (8, 0, 0))
        .team(Team::new(1))
        .place(&mut game);
    Combat::attack(&mut game, shooter, target);
    game.steps(4);
    assert_eq!(Projectiles::projectiles(&game), [Vec3::ZERO]);
    game.step();
    assert_eq!(Projectiles::projectiles(&game), []);
    assert_eq!(Stats::health(&game, target), 100);
}

#[test]
fn a_restored_curve_holds_its_points_and_its_state_within_them() {
    let mut game = volley_match();
    let volley = Shelling::place(&mut game, &shell(120, Num::ZERO, 0, None), Num::ZERO);
    let shooter = Spawn::of(volley.shooter, (0, 0, 0)).place(&mut game);
    let target = Spawn::of(volley.flat, (8, 0, 0))
        .team(Team::new(1))
        .place(&mut game);
    Combat::attack(&mut game, shooter, target);
    game.steps(4);
    let (entity, projectile, &state) = game
        .query::<(Entity, &Projectile, &FlightState)>()
        .single(&game)
        .unwrap();
    let projectile = projectile.clone();
    // A curve of 1 to `2²⁶ + 1` points; a state at most at its last, its end within the world's
    // bound; a state of a line, or a homing flight of a curve's type, refused.
    let Flight::Curve {
        from, to, aimed, ..
    } = projectile.flight()
    else {
        panic!("a curve");
    };
    let of = |points| Flight::Curve {
        from,
        to,
        aimed,
        points,
    };
    let payload = Payload::Attack(ShotDamage {
        action: ActionId::new(0),
        rank: Rank::FIRST,
        amount: Num::int(30),
        outer: None,
        kind: DamageKind::new(0),
        roll: Num::ZERO,
    });
    let made = [0, 1, (1 << 26) + 1, (1 << 26) + 2]
        .map(|points| Projectile::new(shooter, of(points), payload).is_some());
    assert_eq!(made, [false, true, true, false]);
    let curve = |steps, end| {
        FlightState::Curve(CurveState {
            flown: Distance::ZERO,
            steps,
            end,
        })
    };
    let past = Vec3::new(Vec3::BOUND + Num::ONE, Num::ZERO, Num::ZERO);
    let checks = [
        state,
        curve(3, to),
        curve(4, to),
        curve(1, past),
        FlightState::Homing(HomingState::default()),
        FlightState::Line(LineState::default()),
    ]
    .map(|state| state.check(&game, entity));
    assert_eq!(checks, [true, true, false, false, false, false]);
    let homing = Projectile::new(shooter, Flight::Homing { target }, payload);
    assert!(!homing.unwrap().check(&game, entity));
    assert!(projectile.check(&game, entity));
    let negative = RawState::Curve {
        flown: -Num::EPSILON,
        steps: 0,
        end: to,
    };
    let decoded = Binary::decode::<FlightState>(&Binary::encode(&negative));
    assert_eq!(decoded.err(), Some(BinaryError::REFUSED));
}

/// A match of a shelling, a shooter of the weapon `arm` makes at the origin of team 0 attacking a
/// target of a body of 1 m at (8, 0, 0) of team 1: the match, the shooter and the target.
#[derive(Debug)]
struct Shot {
    game: Match,
    shooter: StableId,
    target: StableId,
}

impl Shot {
    fn new(arm: impl FnOnce(Armed) -> Armed, place: impl FnOnce(&mut Match, Shelling)) -> Self {
        Self::of(&shell(120, Num::ZERO, 0, None), arm, place)
    }

    /// As `new`, its shells of `data`.
    fn of(
        data: &ProjectileData,
        arm: impl FnOnce(Armed) -> Armed,
        place: impl FnOnce(&mut Match, Shelling),
    ) -> Self {
        let mut game = volley_match();
        let mut volley = Shelling::place(&mut game, data, Num::ZERO);
        volley.shooter = arm(shooter(volley.shell)).load(&mut game);
        let shooter = Spawn::of(volley.shooter, (0, 0, 0)).place(&mut game);
        let target = Spawn::of(volley.flat, (8, 0, 0))
            .team(Team::new(1))
            .place(&mut game);
        place(&mut game, volley);
        Combat::attack(&mut game, shooter, target);
        Self {
            game,
            shooter,
            target,
        }
    }

    /// Steps its match from its start through tick `tick`.
    fn through(&mut self, tick: u64) {
        self.game.steps(tick + 1);
    }
}

#[test]
fn a_shell_at_the_ground_lands_at_its_point_and_splashes_there() {
    // The shooter attacks the ground at the target's place, (8, 0, 0), in place of the target:
    // its shell ends there in tick 5, as at the target, and its splash of 2 m at the enemies
    // deals the target and an enemy 1.5 m from it 30 each, as no hit of its own lands; the aim
    // holds after the shot (04-capabilities/combat.md, A shot at the ground lands at its point).
    let splash = Splash::new(
        Num::int(2),
        Filter::of_release_relations(RelationSet::Enemies),
        true,
    )
    .unwrap();
    let mut near = None;
    let mut shot = Shot::new(
        |armed| armed.splashing(splash),
        |game, volley| {
            let at = Vec3::new(Num::int(10) + Num::HALF, Num::ZERO, Num::ZERO);
            near = Some(Spawn::of(volley.flat, at).team(Team::new(1)).place(game));
        },
    );
    let ground = AttackAim::Ground(Vec3::from((8, 0, 0)));
    Combat::aim(&mut shot.game, shot.shooter, ground);
    shot.through(4);
    let near = near.unwrap();
    let healths = |shot: &Shot| [shot.target, near].map(|id| Stats::health(&shot.game, id));
    assert_eq!(healths(&shot), [100, 100]);
    shot.through(5);
    assert_eq!(healths(&shot), [70, 70]);
    let progress = shot.game.part::<ActionProgress>(shot.shooter);
    assert_eq!(progress.attack_target(), Some(ground));
}

#[test]
fn a_shell_that_falls_through_a_deck_ends_on_it() {
    // A deck 1 m high over the shooter and the target. The shell at the ground under it, at
    // (8, 0, 0), falls from (4, 3, 0) in tick 5 and meets the deck at x = 4 + 4 × ⅔, where its
    // splash of ½ m reaches an enemy that stands on the deck about (8, 1, 0), its edge ⅓ m away,
    // and not the target under it, a meter down. Over no deck it ends at the target instead
    // (04-capabilities/combat.md, A shot meets the deck over its point).
    let splash = Splash::new(
        Num::HALF,
        Filter::of_release_relations(RelationSet::Enemies),
        true,
    )
    .unwrap();
    for (decked, healths) in [(true, [100, 70]), (false, [70, 100])] {
        let mut above = None;
        let mut shot = Shot::new(
            |armed| armed.splashing(splash.clone()),
            |game, volley| {
                if decked {
                    deck_over(game, Num::ONE);
                }
                let enemy = Spawn::of(volley.flat, (8, 1, 0)).team(Team::new(1));
                above = Some(enemy.place(game));
            },
        );
        let ground = AttackAim::Ground(Vec3::from((8, 0, 0)));
        Combat::aim(&mut shot.game, shot.shooter, ground);
        shot.through(4);
        assert_eq!(
            Projectiles::projectiles(&shot.game),
            [Vec3::from((4, 3, 0))]
        );
        shot.through(5);
        assert_eq!(Projectiles::projectiles(&shot.game), []);
        let units = [shot.target, above.unwrap()];
        assert_eq!(units.map(|id| Stats::health(&shot.game, id)), healths);
    }
}

#[test]
fn a_shells_splash_damages_the_units_of_its_relations_within_its_radius_once_each() {
    // A splash of 2 m at the enemies: the shell ends on the target's center, (8, 0, 0), in tick
    // 5. An enemy whose body's edge lies 1.5 m from it takes the damage, and so does one exactly
    // 2 m away, by the one reach rule; one a bit past 2 m does not, nor an ally within it; the
    // target takes it once, its hit dealing nothing of its own.
    let splash = Splash::new(
        Num::int(2),
        Filter::of_release_relations(RelationSet::Enemies),
        true,
    )
    .unwrap();
    let mut near = Vec::new();
    let mut shot = Shot::new(
        |armed| armed.splashing(splash),
        |game, volley| {
            let half = Num::HALF;
            let at = |x: Num, z: Num| Vec3::new(x, Num::ZERO, z);
            for (position, team) in [
                (at(Num::int(10) + half, Num::ZERO), 1),
                (at(Num::int(11), Num::ZERO), 1),
                (at(Num::int(8), Num::int(3) + Num::EPSILON), 1),
                (at(Num::int(8), -Num::int(2) - half), 0),
            ] {
                near.push(
                    Spawn::of(volley.flat, position)
                        .team(Team::new(team))
                        .place(game),
                );
            }
        },
    );
    shot.through(5);
    let [inside, at_edge, past_edge, ally] = near[..] else {
        panic!("four units near");
    };
    let healths =
        [shot.target, inside, at_edge, past_edge, ally].map(|id| Stats::health(&shot.game, id));
    assert_eq!(healths, [70, 70, 70, 100, 100]);

    // At the allies, 9 m wide, sparing no source: the shooter, a point 8 m away, takes it, and
    // the target, an enemy, does not; sparing its source, the shooter takes nothing.
    let run = |spares_source| {
        let splash = Splash::new(
            Num::int(9),
            Filter::of_release_relations(RelationSet::Allies),
            spares_source,
        )
        .unwrap();
        let mut shot = Shot::new(|armed| armed.splashing(splash), |_, _| {});
        shot.through(5);
        [shot.shooter, shot.target].map(|id| Stats::health(&shot.game, id))
    };
    assert_eq!(run(false), [70, 100]);
    assert_eq!(run(true), [100, 100]);

    // An outer ring of 4 m past a splash of 2 m, dealing 10: an enemy whose edge lies 1.5 m from
    // the end takes the 30, one 3 m away and one exactly 4 m away the ring's 10, once each, and
    // one a bit past 4 m nothing. Of a splash of 0 m in the same ring, the target, whose volume
    // holds the end, takes the 30, and the others within the ring its 10. A ring of a splash of
    // 2 m that falls to 0 at 6 m deals 30 × (6 − d) ÷ 4 at a center d m away on the ground, at
    // least its 10: 15 at 4 m, and 7.5 at 5 m, so 10 (04-capabilities/combat.md, A ring may fall
    // off).
    let ringed = |radius: Num, fall: Option<Num>| {
        let splash = Splash::new(
            radius,
            Filter::of_release_relations(RelationSet::Enemies),
            true,
        )
        .unwrap();
        let splash = splash
            .with_outer(Num::int(4), Box::new([Num::int(10)]))
            .unwrap();
        let splash = match fall {
            Some(fall) => splash.falling(fall),
            None => splash,
        };
        let mut near = Vec::new();
        let mut shot = Shot::new(
            |armed| armed.splashing(splash),
            |game, volley| {
                // Each body 1 m wide, its edge 1.5, 3, 4 and a bit past 4 m from (8, 0, 0).
                for x in [
                    Num::int(10) + Num::HALF,
                    Num::int(12),
                    Num::int(13),
                    Num::int(13) + Num::EPSILON,
                ] {
                    let at = Vec3::new(x, Num::ZERO, Num::ZERO);
                    near.push(Spawn::of(volley.flat, at).team(Team::new(1)).place(game));
                }
            },
        );
        shot.through(5);
        let [inside, between, at_ring, past_ring] = near[..] else {
            panic!("four units near");
        };
        [shot.target, inside, between, at_ring, past_ring].map(|id| Stats::health(&shot.game, id))
    };
    assert_eq!(ringed(Num::int(2), None), [70, 70, 90, 90, 100]);
    assert_eq!(ringed(Num::ZERO, None), [70, 90, 90, 90, 100]);
    assert_eq!(
        ringed(Num::int(2), Some(Num::int(6))),
        [70, 70, 85, 90, 100]
    );
}

#[test]
fn a_flight_that_meets_a_unit_ends_at_the_center_of_its_volume() {
    // A homing bolt of half a meter a tick, its splash 5 m at the enemies, fired from the ground
    // at a unit 20 m up and 8 m along, each body of a radius of 1 m: on a planar map it keeps its
    // launch height, and reaches the unit's body, 7 m along, in its 14th tick, tick 16. Its
    // splash measures from the unit's center, (8, 20, 0): the unit takes the 30, and so do one
    // 4 m beside it in the air and one whose edge lies exactly 5 m from the center; one a bit
    // past that takes nothing, nor one on the ground under it, 20 m away.
    let splash = Splash::new(
        Num::int(5),
        Filter::of_release_relations(RelationSet::Enemies),
        true,
    )
    .unwrap();
    let mut near = Vec::new();
    let mut shot = Shot::of(
        &projectile(true, Num::ZERO, None, false),
        |armed| armed.splashing(splash),
        |game, volley| {
            let edge = Num::int(6);
            for position in [
                Vec3::from((8, 20, 4)),
                Vec3::new(Num::int(8), Num::int(20), -edge),
                Vec3::new(Num::int(8), Num::int(20) + edge + Num::EPSILON, Num::ZERO),
                Vec3::from((8, 0, 0)),
            ] {
                let unit = Spawn::of(volley.flat, (0, 0, 9))
                    .team(Team::new(1))
                    .place(game);
                put(game, unit, position);
                near.push(unit);
            }
        },
    );
    put(&mut shot.game, shot.target, Vec3::from((8, 20, 0)));
    let healths = |shot: &Shot| {
        let units = [shot.target, near[0], near[1], near[2], near[3]];
        units.map(|id| Stats::health(&shot.game, id))
    };
    shot.through(15);
    assert_eq!(healths(&shot), [100; 5]);
    shot.game.step();
    assert_eq!(healths(&shot), [70, 70, 70, 100, 100]);

    // A shell 4 m wide of 1 m a tick, its splash 1 m, flies 10 points from tick 4. Its 8th, in
    // tick 11, is (6.592, 1.92, 0): 3 × 0.04 × 0.8 × 2 + 3 × 0.2 × 0.64 × 6 + 0.512 × 8 along,
    // and 3 × 0.04 × 0.8 × 4 + 3 × 0.2 × 0.64 × 4 up. Its sphere of 2 m meets the target's body
    // there, √(0.408² + 1.92²) = 1.963 m from its edge, which is past the splash's 1 m, and the
    // target it met takes the 30 all the same.
    let splash = Splash::new(
        Num::ONE,
        Filter::of_release_relations(RelationSet::Enemies),
        true,
    )
    .unwrap();
    let wide = shell(30, Num::int(4), 0, None);
    let mut shot = Shot::of(&wide, |armed| armed.splashing(splash), |_, _| {});
    shot.through(10);
    assert_eq!(Stats::health(&shot.game, shot.target), 100);
    shot.game.step();
    assert_eq!(Stats::health(&shot.game, shot.target), 70);
}

#[test]
fn a_shell_scatters_to_the_point_its_two_draws_give_and_follows_no_unit() {
    // A scatter of 3 m: in tick 2 its attack draws twice on its own stream, a distance of 3 m
    // times the first and a turn times the second, from the target's ground point, (8, 0, 0).
    let mut shot = Shot::new(|armed| armed.scattering(Num::int(3)), |_, _| {});
    shot.through(3);
    let mut draws = Rng::new(
        &SegmentSeed::ZERO,
        SCATTER_STREAM,
        shot.shooter.get(),
        Tick::new(2),
    );
    let [distance, turn] = [draws.fraction(), draws.fraction()];
    let distance = Num::int(3) * distance;
    let SinCos { sin, cos } = SinCos::of_degrees(Num::int(360) * turn);
    let to = Vec3::new(Num::int(8) + distance * cos, Num::ZERO, -(distance * sin));
    let Flight::Curve {
        to: aimed_at,
        aimed,
        ..
    } = flight(&mut shot.game)
    else {
        panic!("a curve");
    };
    assert_eq!((aimed_at, aimed), (to, None));
    assert_ne!(to, Vec3::from((8, 0, 0)));
    // At a target on a deck 2 m high, it falls on the deck, and at one under it, on the ground.
    for (stands, height) in [(2, 2), (0, 0)] {
        let mut shot = Shot::new(
            |armed| armed.scattering(Num::int(3)),
            |game, _| deck_over(game, Num::int(2)),
        );
        put(&mut shot.game, shot.target, Vec3::from((8, stands, 0)));
        shot.through(3);
        let Flight::Curve { to: aimed_at, .. } = flight(&mut shot.game) else {
            panic!("a curve");
        };
        assert_eq!(aimed_at, Vec3::new(to.x, Num::int(height), to.z));
    }
    // A scatter of 0 aims at the target itself.
    let mut shot = Shot::new(|armed| armed.scattering(Num::ZERO), |_, _| {});
    shot.through(3);
    let Flight::Curve { aimed, .. } = flight(&mut shot.game) else {
        panic!("a curve");
    };
    assert_eq!(aimed, Some(shot.target));
}

#[test]
fn a_shot_at_a_unit_whose_shots_miss_aims_at_its_point_along_its_facing() {
    // A target at (8, 0, 0) facing 90°, along −z, whose shots aim 3 m behind it: the shell aims at
    // the ground's point (8, 0, 3) and at no unit, and lands there, 3 m from the target, which it
    // leaves whole, as each shot after does (04-capabilities/combat.md, A shot at an attacking jet
    // aims behind it).
    let mut shot = Shot::new(|armed| armed, |_, _| {});
    let behind = (AimOffset::along(Num::int(-3)), Facing::of(Num::int(90)));
    shot.game.insert_parts(shot.target, behind);
    shot.through(3);
    let Flight::Curve {
        to: aimed_at,
        aimed,
        ..
    } = flight(&mut shot.game)
    else {
        panic!("a curve");
    };
    assert_eq!((aimed_at, aimed), (Vec3::from((8, 0, 3)), None));
    // Its shot, as the ground's at the target's point, ends in tick 5.
    shot.through(5);
    assert_eq!(Stats::health(&shot.game, shot.target), 100);
}

#[test]
fn a_patterns_shots_aim_at_the_places_their_clip_has_not_used_then_at_the_target() {
    // Places (0, 3) and (0, −3) about the target, (8, 0, 0), and a clip of 3 that reloads in 20
    // ticks: shots in ticks 2, 12 and 22, and after the reload from tick 20, in 42. Tick 2's
    // draw on its own stream picks below 2, tick 12's takes the place left, tick 22's aims at
    // the target, as the clip used both; the reload frees them, and tick 42 picks below 2 again
    // (09-zero-hour.md, The Scud Storm is an attack its power orders).
    let offsets = [[Num::ZERO, Num::int(3)], [Num::ZERO, Num::int(-3)]];
    let clip = ClipRule {
        shots: NonZeroU16::new(3).unwrap(),
        reload: Ticks::new(20),
        refill: ClipRefill::Time,
    };
    let mut shot = Shot::new(|armed| armed.patterned(&offsets, clip), |_, _| {});
    let (shooter, target) = (shot.shooter.get(), shot.target);
    let pick = |tick| {
        let mut draws = Rng::new(&SegmentSeed::ZERO, PATTERN_STREAM, shooter, Tick::new(tick));
        usize::try_from(draws.below(NonZeroU64::new(2).unwrap())).unwrap()
    };
    let point = |place: usize| {
        let [x, z] = offsets[place];
        Vec3::new(Num::int(8) + x, Num::ZERO, z)
    };
    let mut aim = |steps| {
        shot.game.steps(steps);
        let Flight::Curve { to, aimed, .. } = flight(&mut shot.game) else {
            panic!("a curve");
        };
        (to, aimed)
    };
    let first = pick(2);
    assert_eq!(aim(4), (point(first), None));
    assert_eq!(aim(10), (point(1 - first), None));
    assert_eq!(aim(10).1, Some(target));
    assert_eq!(aim(20), (point(pick(42)), None));
}

#[test]
fn a_target_past_a_weapons_pitch_bound_is_out_of_its_reach() {
    // From −10° to 30°: the target, its center 6 m up and 8 m along, at 36.9°, is past it, and
    // the shooter never attacks; 2 m down, −14°, below it; 4 m up, 26.6°, within it.
    let run = |up: i32| {
        let pitched = |armed: Armed| armed.pitched(Num::int(-10), Num::int(30));
        let mut shot = Shot::new(pitched, |_, _| {});
        put(&mut shot.game, shot.target, Vec3::from((8, up, 0)));
        shot.through(8);
        Stats::health(&shot.game, shot.target)
    };
    assert_eq!([run(6), run(-2), run(4)], [100, 100, 70]);
}
