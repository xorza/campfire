use campfire_orders::OrdersDirective;
use campfire_units::{Facing, GroundPoint, Life, UnitsWorld};

use super::construction::{Building, Rules};
use super::*;
use crate::halves;

/// A hole's scene: the yard's match of a depot's build of one builder, its builders of 10 life,
/// and a hole type of 50 life that rebuilds the depot 3 ticks after it spawns, by the yard's
/// builder of the build in its slot 0.
fn hole_scene() -> (Building, UnitType) {
    let scene = Building::new(Rules::of(Style::Builder));
    let Building {
        mut game,
        shop,
        yard,
    } = scene;
    let hole = Units::load_type(&mut game, TypeScope::Mode, "hole", &UnitTypeCore::default());
    Units::give_type(&mut game, hole, Life::full(Num::int(50)));
    let slots = ActionSlots::new([(yard.build, SlotKind::new(0), Rank::new(1))]);
    Units::give_type(&mut game, yard.builder, slots);
    Units::give_type(&mut game, yard.builder, Life::full(Num::int(10)));
    let spec = RebuildSpec {
        unit_type: shop.depot,
        builder: yard.builder,
        slot: 0,
        action: yard.build,
        delay: Ticks::new(3),
    };
    Units::give_type(&mut game, hole, spec);
    (Building { game, shop, yard }, hole)
}

/// The hole's spawn in `game`: owned by player 0 when `owned`, at the origin, turned 90°.
fn spawn_hole(game: &mut World, hole: UnitType, owned: bool) -> StableId {
    let spawn = Spawn::of(hole, halves(0, 0))
        .team(Team::new(0))
        .angle(Num::int(90));
    let spawn = if owned {
        spawn.owner(PlayerSlot::new(0))
    } else {
        spawn
    };
    spawn.place(game)
}

/// The rebuild of the unit `id`, none for a unit gone.
fn rebuilding(game: &World, id: StableId) -> Option<Rebuilding> {
    game.get::<Rebuilding>(game.entity_of(id)?).copied()
}

/// Whether the unit `id` holds the `rebuilding` tag.
fn tagged(game: &World, id: StableId) -> bool {
    let status = game.part::<StatusTags>(id);
    status.get().contains(Production::REBUILDING.tag())
}

#[test]
fn a_hole_rebuilds_its_building_by_its_builder_and_goes_as_it_completes() {
    // The hole spawns as tick 0 runs: its builder comes 3 ticks later, as tick 3's Mode stage
    // runs, at the hole's place, and places the depot's site there at the hole's 90° for nothing,
    // the gold staying 100, at 10 of its 100 life, which it holds; the hole holds `rebuilding`
    // from then. The builder stands in range and builds from tick 4: the site's 4 ticks grow in
    // ticks 4 to 7, 32.5, 55, 77.5 and 100, and it completes in tick 7, as the hole and its
    // builder leave the match, the depot standing. The builder holds `rebuilder`, which no player
    // selects, so its player's order to walk it away in tick 4 commands nothing, and it builds on
    // (04-capabilities/control.md, An unselectable unit is no player's to command).
    let (
        Building {
            mut game,
            shop,
            yard,
        },
        hole_type,
    ) = hole_scene();
    let hole = spawn_hole(&mut game, hole_type, true);
    game.steps(3);
    assert_eq!(
        rebuilding(&game, hole),
        Some(Rebuilding::Waiting { due: Tick::new(3) })
    );
    assert!(!tagged(&game, hole));
    game.step();
    let [builder] = <[Spawned; 1]>::try_from(Shop::spawned(&mut game, yard.builder)).unwrap();
    let [site] = <[StableId; 1]>::try_from(shop.depots(&mut game)).unwrap();
    let building = Rebuilding::Building {
        site,
        builder: builder.id,
    };
    assert_eq!(rebuilding(&game, hole), Some(building));
    assert!(tagged(&game, hole));
    assert_eq!(builder.owner, Some(PlayerSlot::new(0)));
    assert_eq!(game.part::<Facing>(site).degrees(), Num::int(90));
    assert_eq!(game.part::<Site>(site).holder(), Some(builder.id));
    assert_eq!(game.part::<Life>(site).current(), Num::int(10));
    assert_eq!(shop.gold(&game), 100);
    let status = game.part::<StatusTags>(builder.id);
    assert!(status.get().contains(Production::REBUILDER.tag()));
    let away = OrdersDirective::Move {
        to: GroundPoint {
            x: Num::int(10),
            z: Num::ZERO,
        },
    };
    Production::tick_ordering(&mut game, 0, builder.id, away);
    assert_eq!(game.part::<Life>(site).current(), Num::HALF * 65);
    for life in [110, 155] {
        game.step();
        assert_eq!(game.part::<Life>(site).current(), Num::HALF * life);
        assert_eq!(rebuilding(&game, hole), Some(building));
    }
    game.step();
    assert_eq!(game.part::<Life>(site).current(), Num::int(100));
    assert!(game.get::<Site>(game.unit_entity(site)).is_none());
    assert_eq!(game.entity_of(hole), None);
    assert_eq!(game.entity_of(builder.id), None);
    assert_eq!(shop.depots(&mut game), [site]);
}

#[test]
fn a_rebuild_waits_again_for_a_lost_builder_or_site_and_ends_with_its_hole() {
    // As above, the builder and the site spawn as tick 3 runs; each loss below comes in tick 4,
    // drained as tick 3 ends, and the next builder comes 3 ticks later, in tick 7.
    let lost = |of: fn(Rebuilding) -> StableId| {
        let (
            Building {
                mut game,
                shop,
                yard,
            },
            hole_type,
        ) = hole_scene();
        let hole = spawn_hole(&mut game, hole_type, true);
        game.steps(4);
        let building = rebuilding(&game, hole).unwrap();
        game.drain_life(of(building));
        game.step();
        (game, shop, yard, hole, building)
    };
    let site_of = |building| match building {
        Rebuilding::Building { site, .. } => site,
        other => panic!("{other:?}"),
    };
    let builder_of = |building| match building {
        Rebuilding::Building { builder, .. } => builder,
        other => panic!("{other:?}"),
    };
    // A builder that dies in tick 4, before the site grows, leaves its site at the 10 life it
    // started at, as a new builder comes back to it in tick 7, takes it and builds it on from
    // tick 8; the hole holds `rebuilding` throughout.
    let (mut game, shop, yard, hole, building) = lost(builder_of);
    let site = site_of(building);
    let resuming = Rebuilding::Resuming {
        site,
        due: Tick::new(7),
    };
    assert_eq!(rebuilding(&game, hole), Some(resuming));
    assert!(tagged(&game, hole));
    game.steps(2);
    assert_eq!(game.part::<Life>(site).current(), Num::int(10));
    game.step();
    // The dead builder's body stays beside the new one, of the next id after the site's.
    let builders = Shop::spawned(&mut game, yard.builder);
    let [dead, back] = <[Spawned; 2]>::try_from(builders).unwrap();
    assert_eq!(dead.id, builder_of(building));
    assert!(back.id > site);
    let back_building = Rebuilding::Building {
        site,
        builder: back.id,
    };
    assert_eq!(rebuilding(&game, hole), Some(back_building));
    assert_eq!(shop.depots(&mut game), [site]);
    game.step();
    assert_eq!(game.part::<Site>(site).holder(), Some(back.id));
    assert_eq!(game.part::<Life>(site).current(), Num::HALF * 65);
    // A site that dies in tick 5, as its rebuild waits to resume in tick 7, sets the wait again
    // from its death: the next builder comes in tick 8, not 7.
    let (mut game, _, _, hole, building) = lost(builder_of);
    game.drain_life(site_of(building));
    game.step();
    let waiting = Rebuilding::Waiting { due: Tick::new(8) };
    assert_eq!(rebuilding(&game, hole), Some(waiting));
    game.steps(2);
    assert_eq!(rebuilding(&game, hole), Some(waiting));
    game.step();
    assert!(matches!(
        rebuilding(&game, hole),
        Some(Rebuilding::Building { .. })
    ));
    // A site that dies takes its builder out of the match with no death, and the hole waits
    // again, of no `rebuilding`, for a builder that places a new site in tick 7.
    let (mut game, shop, yard, hole, building) = lost(site_of);
    let builder = builder_of(building);
    assert_eq!(game.entity_of(builder), None);
    let waiting = Rebuilding::Waiting { due: Tick::new(7) };
    assert_eq!(rebuilding(&game, hole), Some(waiting));
    assert!(!tagged(&game, hole));
    game.steps(3);
    // The dead site's body stays beside the new one.
    let [dead, again] = <[StableId; 2]>::try_from(shop.depots(&mut game)).unwrap();
    assert_eq!(dead, site_of(building));
    assert!(game.get::<Dead>(game.unit_entity(dead)).is_some());
    assert_eq!(
        rebuilding(&game, hole),
        Some(Rebuilding::Building {
            site: again,
            builder: Shop::spawned(&mut game, yard.builder)[0].id,
        })
    );
    assert!(tagged(&game, hole));
    let [_] = <[Spawned; 1]>::try_from(Shop::spawned(&mut game, yard.builder)).unwrap();
    // A hole that dies takes its builder out of the match, and its site stays, unbuilt.
    let (mut game, shop, _, hole, building) = {
        let (
            Building {
                mut game,
                shop,
                yard,
            },
            hole_type,
        ) = hole_scene();
        let hole = spawn_hole(&mut game, hole_type, true);
        game.steps(4);
        let building = rebuilding(&game, hole).unwrap();
        game.drain_life(hole);
        game.step();
        (game, shop, yard, hole, building)
    };
    assert_eq!(game.entity_of(builder_of(building)), None);
    let site = site_of(building);
    game.steps(5);
    assert_eq!(shop.depots(&mut game), [site]);
    assert_eq!(game.part::<Life>(site).current(), Num::HALF * 65);
    assert!(game.get::<Site>(game.unit_entity(site)).is_some());
    assert!(
        game.entity_of(hole)
            .is_none_or(|entity| game.get::<Dead>(entity).is_some())
    );
    // The dead hole's rebuild ended with it.
    assert_eq!(rebuilding(&game, hole), None);
    // A hole that leaves the match in tick 1, as it waits, brings no builder as its wait would
    // have ended.
    let (Building { mut game, yard, .. }, hole_type) = hole_scene();
    let hole = spawn_hole(&mut game, hole_type, true);
    let entity = game.unit_entity(hole);
    game.end_life(entity, Tick::new(1));
    game.steps(4);
    assert_eq!(game.entity_of(hole), None);
    assert_eq!(Shop::spawned(&mut game, yard.builder).len(), 0);
    // A hole of no owner rebuilds nothing: its rebuild ends as it comes due in tick 3, and no
    // builder comes.
    let (
        Building {
            mut game,
            shop,
            yard,
        },
        hole_type,
    ) = hole_scene();
    let hole = spawn_hole(&mut game, hole_type, false);
    game.steps(3);
    assert!(rebuilding(&game, hole).is_some());
    game.steps(7);
    assert_eq!(rebuilding(&game, hole), None);
    assert_eq!(Shop::spawned(&mut game, yard.builder).len(), 0);
    assert_eq!(shop.depots(&mut game).len(), 0);
}
