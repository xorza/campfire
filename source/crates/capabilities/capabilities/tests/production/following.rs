use campfire_names::{Filter, Filters};
use campfire_orders::OrdersDirective;
use campfire_sim::Position;
use campfire_units::{GroundPoint, Life, Lifespan, Tether, Tethered};
use campfire_values::RelationSet;

use super::construction::{Building, Rules};
use super::*;
use crate::{halves, share};

/// A drone type of a half meter that walks a meter a tick, follows its maker every 2 ticks,
/// guarding 6 m off and settling within 1 m, and mends its maker below 0.61 of its life by a
/// repair of 30 life a second of allied units from 1 m of their bodies.
fn drone_type(game: &mut Match) -> UnitType {
    let drone = Units::load_type(game, TypeScope::Mode, "drone", &UnitTypeCore::default());
    let body = BodyForm::new(BodyShape::circle(Num::HALF).unwrap(), Layer::FIRST);
    Units::give_type(game, drone, body);
    Units::give_type(game, drone, MoveStep::new(Num::ONE).unwrap());
    let meters = |m| Distance::new(Num::int(m)).unwrap();
    let follow = FollowSpec {
        period: Ticks::new(2),
        guard: FollowGuardData {
            range: meters(6),
            settle: meters(1),
        },
        attack: None,
        scout: None,
        mend: Some(share("0.61")),
    };
    Units::give_type(game, drone, follow);
    let repair = RepairSpec {
        rate: RepairRate::Amount(Num::int(30)),
        targets: Filters::from([Filter::of_release_relations(RelationSet::Allies)]),
        reach: meters(1),
        idle: None,
    };
    Units::give_type(game, drone, repair);
    drone
}

#[test]
fn a_tied_follower_guards_round_its_maker_and_mends_it_by_its_amount_below_its_share() {
    // A builder of 100 life at the origin, and its drone 5 m off along x, tied to it. The drone
    // looks as the tick it spawned in runs: idle, 5 m from its point, its maker's place of no
    // offset, past its settle of 1 m, it draws an offset of 6 m on the ground and walks to its
    // maker's place moved by it, and looks again 2 ticks on (04-capabilities/production.md, A tied
    // unit may follow its maker).
    let Building { mut game, yard, .. } = Building::new(Rules::of(Style::Alone));
    Units::give_type(&mut game, yard.builder, Life::full(Num::int(100)));
    let drone_type = drone_type(&mut game);
    let maker = yard.builder(&mut game, Vec3::ZERO, Team::new(0), 0);
    let tie = Tethered::to(maker, Tether::Dies);
    let drone = Spawn::of(drone_type, halves(10, 0))
        .team(Team::new(0))
        .parts((Owner::new(PlayerSlot::new(0)), tie))
        .place(&mut game);
    let start = game.resource::<SimTick>().start();
    game.step();
    let follower = *game.part::<Follower>(drone);
    let offset = follower.offset().expect("its guard drew an offset");
    assert_eq!(game.part::<Destination>(drone).get(), Some(offset));
    assert_eq!(offset.y, Num::ZERO);
    // Each component of the offset is rounded once from 6 m turned, so its length is within a
    // bit of each of 6 m.
    assert!((offset.length() - Num::int(6)).abs() <= Num::EPSILON * 2);
    assert_eq!(follower.next(), start.after(Ticks::new(2)));
    assert_eq!(game.part::<Repairer>(drone).order(), None);

    // Hurt to 60 of 100, below 0.61, its maker is mended at the drone's next look: it walks to
    // reach it, holds it, and heals it its 30 life a second, a life a tick at 30 Hz, from the tick
    // it holds it (04-capabilities/production.md, A follower mends its maker;
    // 04-capabilities/production.md, A repair's rate is a share or an amount).
    game.part_mut::<Life>(maker).take(Num::int(40));
    game.step();
    let ordered = RepairOrder {
        target: maker,
        holds: false,
    };
    let mut ticks = 0;
    while game.part::<Repairer>(drone).order()
        != Some(RepairOrder {
            holds: true,
            ..ordered
        })
    {
        assert_eq!(game.part::<Life>(maker).current(), Num::int(60));
        game.step();
        ticks += 1;
        assert!(ticks <= 12, "the drone holds its maker within 12 ticks");
    }
    // The tick it comes to hold its maker heals it too, as repair heals after its run.
    assert_eq!(game.part::<Life>(maker).current(), Num::int(61));
    for life in 62..65 {
        game.step();
        assert_eq!(game.part::<Life>(maker).current(), Num::int(life));
    }
}

#[test]
fn a_driven_unit_goes_straight_to_its_makers_moves_and_ends_as_its_maker_is_blocked() {
    // A post of no walk at the origin, of a drive of a meter a tick, 2 m after two moves within 3
    // ticks, its tied unit's life ending within 4 ticks of the post's block, and its beam 10 m off
    // along x, tied to it, driven from 2 ticks after its spawn on (04-capabilities/production.md, A
    // tied unit may be driven).
    let Building { mut game, .. } = Building::new(Rules::of(Style::Alone));
    let core = UnitTypeCore::default();
    let post = Units::load_type(&mut game, TypeScope::Mode, "post", &core);
    let beam = Units::load_type(&mut game, TypeScope::Mode, "beam", &core);
    let mark = Units::load_type(&mut game, TypeScope::Mode, "mark", &core);
    let drive = DriveSpec {
        step: Num::ONE,
        fast: Some(FastDrive {
            step: Num::int(2),
            within: Ticks::new(3),
        }),
        cut: Some(Ticks::new(4)),
    };
    Units::give_type(&mut game, post, drive);
    let driven_spec = DrivenSpec {
        delay: Ticks::new(2),
    };
    Units::give_type(&mut game, beam, driven_spec);
    let owner = Owner::new(PlayerSlot::new(0));
    let maker = Spawn::of(post, (0, 0, 0))
        .team(Team::new(0))
        .parts(owner)
        .place(&mut game);
    let tie = Tethered::to(maker, Tether::Leaves);
    let driven = Spawn::of(beam, (10, 0, 0))
        .team(Team::new(0))
        .parts((owner, tie))
        .place(&mut game);
    // A unit of no driven type tied to the post goes nowhere as the post is moved, nor ends.
    let fixed = Spawn::of(mark, (-10, 0, 0))
        .team(Team::new(0))
        .parts((owner, tie))
        .place(&mut game);
    let at = |game: &Match| game.part::<Position>(driven).get();
    let to = |z| OrdersDirective::Move {
        to: GroundPoint {
            x: Num::int(10),
            z: Num::int(z),
        },
    };
    // A move of the post, which walks not, is its beam's goal, which it waits 2 ticks to go to, a
    // meter a tick, straight.
    let start = game.resource::<SimTick>().start();
    Production::tick_ordering(&mut game, 0, maker, to(20));
    assert_eq!(
        game.part::<Driving>(driven).goal(),
        Some(Vec3::from((10, 0, 20)))
    );
    assert_eq!(at(&game), Vec3::from((10, 0, 0)));
    game.steps(3);
    assert_eq!(
        game.resource::<SimTick>().start(),
        start.after(Ticks::new(4))
    );
    assert_eq!(at(&game), Vec3::from((10, 0, 2)));
    // A move 4 ticks after the last goes at its step; one the tick after, within 3 of it, at its
    // fast step of 2 m.
    Production::tick_ordering(&mut game, 0, maker, to(20));
    assert!(!game.part::<Driving>(driven).fast());
    assert_eq!(at(&game), Vec3::from((10, 0, 3)));
    Production::tick_ordering(&mut game, 0, maker, to(20));
    assert!(game.part::<Driving>(driven).fast());
    assert_eq!(at(&game), Vec3::from((10, 0, 5)));

    // Its post blocked from casting, it takes no move, and its beam's life ends 4 ticks on, at
    // the tick its block first shows.
    game.insert_parts(maker, StatusTags::from([Production::CONSTRUCTING]));
    let blocked = game.resource::<SimTick>().start();
    Production::tick_ordering(&mut game, 0, maker, to(0));
    assert_eq!(
        game.part::<Driving>(driven).goal(),
        Some(Vec3::from((10, 0, 20)))
    );
    assert_eq!(at(&game), Vec3::from((10, 0, 7)));
    let ends = game.part::<Lifespan>(driven).ends();
    assert_eq!(ends, blocked.after(Ticks::new(4)));
    while game.resource::<SimTick>().start() < ends {
        game.step();
    }
    assert!(game.try_part::<Position>(driven).is_none());
    assert_eq!(game.part::<Position>(fixed).get(), Vec3::from((-10, 0, 0)));
    assert!(game.try_part::<Lifespan>(fixed).is_none());
}
