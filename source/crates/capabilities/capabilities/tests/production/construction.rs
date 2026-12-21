use std::num::NonZeroU32;
use std::sync::Arc;

use bevy_ecs::change_detection::DetectChanges;
use bevy_ecs::entity::Entity;
use bevy_ecs::query::With;
use bevy_ecs::system::SystemState;
use campfire_actions::internals::TestAction;
use campfire_actions::{
    ActionBook, ActionKind, ActionRange, Actions, Aim, PlayerCooldowns, SlotCooling, SlotTimes,
};
use campfire_combat::{Combat, DamageCause};
use campfire_declarations::ServerForm;
use campfire_geometry::{Bounds, Grid, GridReach, Polygon};
use campfire_names::Filter;
use campfire_navigation::{Navigation, Walker};
use campfire_orders::OrdersDirective;
use campfire_players::ModePlays;
use campfire_production::internals::TestBuild;
use campfire_sim::{EntityIndex, Position, SnapshotError};
use campfire_units::{
    BuildTarget, CellSplit, Deaths, Ground, GroundPoint, HeightGrid, Leader, Life, Lifespan,
    LivingSpawns, LoweredSample, LoweredSamples, MapBook, MapSpace, MatchGround, PlayArea, Remains,
    SeenBy, SpawnOf, StatId, Surface, Surfaces, UnitsWorld, Wall,
};
use campfire_values::{DeathKind, RelationSet, Share, TagProperties, TeamSet};
use campfire_vision::{Sight, Vision};

use super::*;
use crate::{halves, share};

/// A build of slot 0 at (`x`, `z`), its box unturned.
const fn at_point(x: i64, z: i64) -> OrdersDirective {
    let target = BuildTarget::Point {
        at: GroundPoint {
            x: Num::int(x),
            z: Num::int(z),
        },
        angle: Num::ZERO,
    };
    OrdersDirective::Build { slot: 0, target }
}

/// A build of slot 0 at the site `site`.
const fn at_site(site: StableId) -> OrdersDirective {
    OrdersDirective::Build {
        slot: 0,
        target: BuildTarget::Site(site),
    }
}

/// How a yard's build starts, how it grows and where it places, and its depot's body.
#[derive(Debug, Clone)]
pub(super) struct Rules<'a> {
    form: BodyForm,
    start: BuildStart,
    cooldown: Ticks,
    life: Option<Ticks>,
    style: Style<'a>,
    near: Vec<PlacementCheck>,
    away: Vec<PlacementCheck>,
    walls: Vec<Wall>,
}

impl<'a> Rules<'a> {
    pub(super) fn of(style: Style<'a>) -> Self {
        Rules {
            form: BodyForm::new(
                BodyShape::box_sized([Num::int(4), Num::int(2)]).unwrap(),
                Layer::FIRST,
            ),
            start: BuildStart::Arrival,
            cooldown: Ticks::ZERO,
            life: None,
            style,
            near: Vec::new(),
            away: Vec::new(),
            walls: Vec::new(),
        }
    }
}

/// A yard's match: a depot's build, of the shop's depot.
#[derive(Debug, Clone, Copy)]
pub(super) struct Yard {
    pub(super) build: ActionId,
    pub(super) builder: UnitType,
}

/// A construction scene: an ordering match with the shop's and the yard's types loaded, by
/// `rules`.
#[derive(Debug)]
pub(super) struct Building {
    pub(super) game: Match,
    pub(super) shop: Shop,
    pub(super) yard: Yard,
}

impl Building {
    pub(super) fn new(rules: Rules<'_>) -> Self {
        Self::of(ordering_match(), rules)
    }

    /// The scene in `game`, a shop's match of `ORDERING`.
    fn of(mut game: Match, rules: Rules<'_>) -> Self {
        let shop = Shop::place(&mut game);
        let yard = Yard::place(&mut game, shop, rules);
        Self { game, shop, yard }
    }
}

impl Yard {
    /// A match of production and its orders over 1 m cells from (−20, −20) to (20, 20), with its
    /// `walls`, for walkers of a half meter. Its depot is of the rules' body, a box of 4 by 2 m
    /// unless they name another, of 100 life; its build,
    /// within 1 m, takes 4 ticks and 15 gold, its site starting at 0.1 of its life, a cancel giving
    /// back 0.5. Player 0 holds 100 gold.
    fn place(game: &mut Match, shop: Shop, rules: Rules<'_>) -> Self {
        let depot = shop.depot;
        let form = rules.form;
        Shop::give(game, depot, form);
        Shop::give(game, depot, Life::full(Num::int(100)));
        let bounds = Bounds::new([Num::int(-20); 2], [Num::int(20); 2]).unwrap();
        MapBook::amend(game, |_, map| map.bounds = bounds);
        PlayArea::set(game, bounds);
        let walker = Walker {
            layer: Layer::FIRST,
            radius: Distance::new(Num::HALF).unwrap(),
            tramples: false,
            surfaces: Surfaces::FIRST,
        };
        let grid = Grid::new(Num::ONE, bounds).unwrap();
        Navigation::load_walls(game, &rules.walls);
        Navigation::load_pathing(game, grid, [walker]);
        let gold = shop.gold;
        let player = PlayerSlot::new(0);
        Players::spawn(game, 1, 1);
        game.player_resources_mut(player)
            .unwrap()
            .try_gain(gold, 100, GainKind::Script)
            .unwrap();
        let cost = ResourceAmount {
            resource: gold,
            amount: 15,
        };
        let build = TestBuild {
            range: Num::ONE,
            time: Ticks::new(4),
            cooldown: rules.cooldown,
            resource_cost: Some(cost),
            build: NewBuild {
                unit_type: depot,
                form,
                start: rules.start,
                style: rules.style,
                start_life: Some(share("0.1")),
                refund: share("0.5"),
                life: rules.life,
                near: rules.near,
                away: rules.away,
            },
        };
        let build = Production::add_build(game, build);
        // Builders, of a half meter, walk a meter a tick.
        let builder = Units::load_type(game, TypeScope::Mode, "builder", &UnitTypeCore::default());
        Units::give_type(
            game,
            builder,
            BodyForm::new(BodyShape::circle(Num::HALF).unwrap(), Layer::FIRST),
        );
        Units::give_type(game, builder, MoveStep::new(Num::ONE).unwrap());
        Units::give_type(game, builder, Builder::default());
        Self { build, builder }
    }

    /// A builder of `team`, owned by player `owner`, at `position`, of a half meter, that walks a
    /// meter a tick, with the build in its slot 0.
    pub(super) fn builder(
        self,
        game: &mut World,
        position: impl Into<Vec3>,
        team: Team,
        owner: u32,
    ) -> StableId {
        let position = position.into();
        let build = self.build;
        let slots = TimedSlots::new(ActionSlots::new([(build, SlotKind::new(0), Rank::new(1))]));
        let parts = (Owner::new(PlayerSlot::new(owner)), slots);
        Spawn::of(self.builder, position)
            .team(team)
            .parts(parts)
            .place(game)
    }
}

#[test]
fn a_build_walks_into_range_pays_and_places_a_site_that_grows_to_its_life() {
    // A builder at (−10, 0) builds at the origin: the depot's box would span x −2 to 2 and z −1
    // to 1. Its build reaches 1 m from its body's edge, so from x = −3.5; it walks there a meter
    // a tick, from tick 0, and stands at −3 as tick 7 begins. Tick 7 pays 15 gold, spawns the
    // site at 10 of its 100 life, and ends the order: an `alone` site grows by itself. Its gain
    // is 90 over 4 ticks: 22.5 in each Mode stage, 32.5, 55, 77.5 and 100, which completes it in
    // tick 10. The depot holds Charge, a cast of a cooldown of 30 ticks that starts cooling:
    // ready at tick 37 as its site spawns, and again at tick 40 as the site completes.
    let Building {
        mut game,
        shop,
        yard,
    } = Building::new(Rules::of(Style::Alone));
    let charge = TestAction {
        cooldown: Ticks::new(30),
        cooling: SlotCooling {
            starts: true,
            ..SlotCooling::default()
        },
        ..TestAction::new(
            ActionKind::Cast,
            Aim::None,
            ActionRange::Global,
            Ticks::ZERO,
        )
    };
    let charge = Actions::add(&mut game, "charge", charge);
    let held = ActionSlots::new([(charge, SlotKind::new(0), Rank::new(1))]);
    Shop::give(&mut game, shop.depot, held);
    let builder = yard.builder(&mut game, halves(-20, 0), Team::new(0), 0);
    Production::build_at(&mut game, builder, 0, 0);
    for _ in 1..7 {
        assert_eq!((shop.depots(&mut game), shop.gold(&game)), (vec![], 100));
        game.step();
    }
    let lives = [65, 110, 155, 200].map(|halves| Num::HALF * halves);
    for (tick, life) in (7..=10).zip(lives) {
        game.step();
        let [depot] = <[StableId; 1]>::try_from(shop.depots(&mut game)).unwrap();
        if tick == 7 {
            // A restore checks a site's time against its build's, 4 ticks, and its progress
            // against that time: a site of 4 ticks passes and one of 5 fails; a progress of 4
            // passes, and one a bit past it fails.
            let site = game.part::<Site>(depot);
            let entity = game.unit_entity(depot);
            let gold = |amount| ResourceAmount {
                resource: shop.gold,
                amount,
            };
            let of = |time, paid: &[ResourceAmount]| {
                Site::new(SiteStart {
                    action: site.action(),
                    rank: site.rank(),
                    time,
                    gain: Num::ZERO,
                    paid,
                    holder: None,
                })
            };
            let of_time = |time| of(time, &[gold(15)]);
            assert_eq!(site.time(), Num::int(4));
            assert!(of_time(Num::int(4)).check(&game, entity));
            assert!(!of_time(Num::int(5)).check(&game, entity));
            // A site paid what its player's price made of its build's cost, the 15 gold a
            // cancel refunds: one that paid 1 or 16 passes, as a price may make each, and one
            // that paid nothing, or less than none, fails.
            for paid in [&[gold(1)][..], &[gold(16)]] {
                assert!(of(Num::int(4), paid).check(&game, entity));
            }
            for paid in [&[gold(-1)][..], &[]] {
                assert!(!of(Num::int(4), paid).check(&game, entity));
            }
            let longer = of_time(Num::int(8));
            let mut restored = SiteProgress::default();
            restored.grow(&longer, Num::int(4));
            assert!(restored.check(&game, entity));
            restored.grow(&longer, Num::EPSILON);
            assert!(!restored.check(&game, entity));
        }
        let ready = game.part::<SlotTimes>(depot).slot(0).unwrap().ready_at;
        let ready_at = if tick < 10 { 37 } else { 40 };
        assert_eq!(ready, Tick::new(ready_at), "tick {tick}");
        let progress = (tick < 10).then(|| Num::int(tick - 6));
        assert_eq!(
            Production::site(&game, depot),
            (life, progress),
            "tick {tick}"
        );
        let status = *game.part::<StatusTags>(depot);
        // A site that grew in the tick is being built too.
        let constructing = StatusTags::from([Production::CONSTRUCTING, Production::BEING_BUILT]);
        assert_eq!(
            status,
            if tick < 10 {
                constructing
            } else {
                StatusTags::default()
            }
        );
        // The site that completes joins the completed sites, which no mode answers here, and the
        // units made in its tick.
        let completed = if tick < 10 { vec![] } else { vec![depot] };
        let sites = &game.resource::<CompletedSites>().0;
        assert_eq!(sites.iter().copied().collect::<Vec<_>>(), completed);
        let made = game
            .resource::<MadeUnits>()
            .of(Tick::new(u64::try_from(tick).unwrap()));
        assert_eq!(made, completed, "tick {tick}");
    }
    assert_eq!(shop.gold(&game), 85);
    assert_eq!(Production::order_of(&game, builder), None);
    assert_eq!(game.part::<Position>(builder).get(), halves(-6, 0));
}

#[test]
fn a_site_that_flattens_lowers_the_ground_under_its_body_and_a_restore_keeps_it() {
    // A ground of 5 × 5 samples 2 m apart from (−4, −4), a step of 1 m, all at 9 m but the row of
    // z = 0, at 9, 4, 6, 8 and 9 m. The depot's box at the origin spans x −2 to 2 and z −1 to 1,
    // so it holds the samples at x −2, 0 and 2 of that row, of 4, 6 and 8 m: their mean is 6, and
    // the ground at its center is 6 m, so they and their neighbours, the rows of z −2 to 2, go
    // down to 6 m where they stand higher: the 9s of those rows and the 8, the samples 5 to 10
    // and 13 to 19, row after row from the first.
    let scene = || {
        let mut samples = vec![9; 25];
        samples[10..15].copy_from_slice(&[9, 4, 6, 8, 9]);
        let grid = HeightGrid::new([Num::int(-4); 2], Num::int(2), Num::ONE, 5, samples).unwrap();
        let ground = Ground::new(grid, CellSplit::ZeroTwo, None).unwrap();
        let mut game = ordering_match();
        MapBook::amend(&mut game, |_, map| {
            map.space = Arc::new(MapSpace::Planar(ground));
        });
        let mut building = Building::of(game, Rules::of(Style::Alone));
        Shop::give(&mut building.game, building.shop.depot, Flattens);
        building
    };
    let lowered = |game: &World| {
        let entity = game.match_entity().unwrap();
        let samples = game.get::<LoweredSamples>(entity).unwrap();
        let sample = |sample: &LoweredSample| [sample.index, u32::from(sample.height)];
        samples.iter().map(sample).collect::<Vec<_>>()
    };
    let height = |game: &World, x: i64, z: i64| {
        let at = Vec3::new(Num::int(x), Num::ZERO, Num::int(z));
        game.resource::<MatchGround>().point(at).y
    };
    let Building {
        mut game,
        shop,
        yard,
    } = scene();
    let builder = yard.builder(&mut game, halves(-20, 0), Team::new(0), 0);
    Production::build_at(&mut game, builder, 0, 0);
    game.steps(6);
    assert_eq!(lowered(&game), Vec::<[u32; 2]>::new());
    assert_eq!(height(&game, 2, 0), Num::int(8));
    // Tick 7 places the site, on the ground it flattened.
    game.step();
    let [depot] = <[StableId; 1]>::try_from(shop.depots(&mut game)).unwrap();
    let flat = [5, 6, 7, 8, 9, 10, 13, 14, 15, 16, 17, 18, 19].map(|index| [index, 6]);
    assert_eq!(lowered(&game), flat);
    let depot_at = game.part::<Position>(depot).get();
    assert_eq!(
        game.resource::<MatchGround>().point(depot_at).y,
        Num::int(6)
    );
    // The 8 and a 9 beside the box go down to 6; the 4 stays below it, and the rows of z = −4 and
    // 4, past the neighbours, stay at 9.
    let heights = [(2, 0), (-4, -2), (-2, 0), (0, -4), (0, 4)].map(|(x, z)| height(&game, x, z));
    assert_eq!(heights, [6, 6, 4, 9, 9].map(Num::int));
    // A restore holds the lowered samples, and its ground follows them as its next tick begins.
    let mut restored = scene().game;
    let held: Vec<Entity> = restored
        .query_filtered::<Entity, With<StableId>>()
        .iter(&restored)
        .collect();
    for entity in held {
        restored.despawn(entity);
    }
    Release::restore_into(&game, &mut restored);
    assert_eq!(lowered(&restored), flat);
    for game in [&mut game, &mut restored] {
        game.step();
    }
    assert_eq!(
        restored.resource::<MatchGround>(),
        game.resource::<MatchGround>()
    );
    assert_eq!(height(&restored, 2, 0), Num::int(6));
}

#[test]
fn a_completed_site_frees_its_units_out_of_its_exit_in_their_order() {
    // As in the first test, the depot's site completes in tick 10. A depot that frees a grunt and
    // a builder spawns both in that tick, the grunt first, of its team and player, in the cell of
    // its exit at (3.5, 0.5), as a trained unit comes out; one that frees nothing spawns none.
    for frees in [false, true] {
        let Building {
            mut game,
            shop,
            yard,
        } = Building::new(Rules::of(Style::Alone));
        let free: Box<[UnitType]> = if frees {
            Box::new([shop.grunt, yard.builder])
        } else {
            Box::new([])
        };
        let exit = FramePoint::new([Num::int(7) / Num::int(2), Num::HALF]);
        let spec = ProducerSpec {
            queue: NonZeroU8::new(1).unwrap(),
            exit,
            rally: None,
            gathers: false,
            free,
            places: Box::new([]),
            doors: None,
        };
        Shop::give(&mut game, shop.depot, spec);
        // A grunt walks as the grid's walker of half a meter, so its spawn finds its cell.
        let walker = Walker {
            layer: Layer::FIRST,
            radius: Distance::new(Num::HALF).unwrap(),
            tramples: false,
            surfaces: Surfaces::FIRST,
        };
        Shop::give(&mut game, shop.grunt, walker);
        let builder = yard.builder(&mut game, halves(-20, 0), Team::new(0), 0);
        Production::build_at(&mut game, builder, 0, 0);
        for _ in 1..10 {
            game.step();
        }
        assert_eq!(Shop::spawned(&mut game, shop.grunt), [], "frees {frees}");
        game.step();
        let grunts = Shop::spawned(&mut game, shop.grunt);
        let builders = Shop::spawned(&mut game, yard.builder);
        let freed = Spawned {
            id: StableId::MATCH,
            team: Team::new(0),
            position: halves(7, 1),
            owner: Some(PlayerSlot::new(0)),
        };
        let place = |spawned: &Spawned| Spawned {
            id: StableId::MATCH,
            ..*spawned
        };
        if frees {
            assert_eq!(grunts.iter().map(place).collect::<Vec<_>>(), [freed]);
            assert_eq!(builders.len(), 2);
            assert_eq!(place(&builders[1]), freed);
            assert!(grunts[0].id < builders[1].id);
        } else {
            assert_eq!((grunts.len(), builders.len()), (0, 1));
        }
        // A depot spawned whole, not as a site, at (10, 0), frees them as it spawns, out of its
        // exit at (13.5, 0.5) (04-capabilities/production.md, A building that spawns whole frees
        // its units).
        shop.hall(&mut game, halves(20, 0));
        let grunts = Shop::spawned(&mut game, shop.grunt);
        let builders = Shop::spawned(&mut game, yard.builder);
        let whole = Spawned {
            position: halves(27, 1),
            ..freed
        };
        if frees {
            assert_eq!(place(&grunts[1]), whole);
            assert_eq!((grunts.len(), builders.len()), (2, 3));
            assert_eq!(place(&builders[2]), whole);
        } else {
            assert_eq!((grunts.len(), builders.len()), (0, 1));
        }
        // Two depots a map places in one batch, the second, at (−6, −10), over the exit of the
        // first, at (−10, −10), whose exit is at (−6.5, −9.5): each stands before either frees a
        // unit, so the first's grunt, a walker of half a meter, comes out clear of both,
        // in the open cell nearest its exit. The boxes cover z from −11 to −9, and a walker of
        // half a meter stands no closer than z = −8.5, a meter from the exit; the second's comes
        // out of its own exit, at (−2.5, −9.5), which is clear.
        Spawner::spawn_all(&mut game, |batch| {
            for at in [halves(-20, -20), halves(-12, -20)] {
                shop.hall_spawn(at).place_in(batch);
            }
        });
        let grunts = Shop::spawned(&mut game, shop.grunt);
        let builders = Shop::spawned(&mut game, yard.builder);
        if frees {
            let [clear, out] =
                [halves(-13, -17), halves(-5, -19)].map(|position| Spawned { position, ..freed });
            assert_eq!([place(&grunts[2]), place(&grunts[3])], [clear, out]);
            assert_eq!((grunts.len(), builders.len()), (4, 5));
        } else {
            assert_eq!((grunts.len(), builders.len()), (0, 1));
        }
    }
}

#[test]
fn a_depot_spawned_whole_keeps_its_spawns_and_a_restore_sends_none_again() {
    // A depot that keeps two spawns, a grunt and a forge in turn, spawned whole at (10, 0): both
    // leave its exit at (13.5, 0.5) as it spawns; a restore of the next tick holds those two, and
    // sends none again (04-capabilities/production.md, A building that spawns whole frees its
    // units). The forge it loses comes back as the next in turn, a grunt
    // (04-capabilities/production.md, Spawns take their types in turn).
    let scene = || {
        let Building { mut game, shop, .. } = Building::new(Rules::of(Style::Alone));
        let spec = ProducerSpec {
            queue: NonZeroU8::new(1).unwrap(),
            exit: FramePoint::new([Num::int(7) / Num::int(2), Num::HALF]),
            rally: None,
            gathers: false,
            free: Box::new([]),
            places: Box::new([]),
            doors: None,
        };
        Shop::give(&mut game, shop.depot, spec);
        let spawns = SpawnSpec {
            unit_types: [shop.grunt, shop.forge].into(),
            count: NonZeroU8::new(2).unwrap(),
            replace: Ticks::new(5),
            led: false,
        };
        Shop::give(&mut game, shop.depot, spawns);
        Shop::give(&mut game, shop.forge, Life::full(Num::int(10)));
        (game, shop)
    };
    let (mut game, shop) = scene();
    shop.hall(&mut game, halves(20, 0));
    let at = |game: &mut Match| {
        let mut spawned = Shop::spawned(game, shop.grunt);
        spawned.extend(Shop::spawned(game, shop.forge));
        spawned
            .iter()
            .map(|spawn| spawn.position)
            .collect::<Vec<_>>()
    };
    assert_eq!(at(&mut game), [halves(27, 1); 2]);
    let count = |game: &mut Match, unit_type| Shop::spawned(game, unit_type).len();
    assert_eq!(
        [count(&mut game, shop.grunt), count(&mut game, shop.forge)],
        [1, 1]
    );
    game.step();
    let (mut restored, _) = scene();
    let players: Vec<Entity> = restored
        .query_filtered::<Entity, With<StableId>>()
        .iter(&restored)
        .collect();
    for player in players {
        restored.despawn(player);
    }
    Release::restore_into(&game, &mut restored);
    assert_eq!(at(&mut restored).len(), 2);
    restored.step();
    assert_eq!(at(&mut restored).len(), 2);
    let forge = Shop::spawned(&mut game, shop.forge)[0].id;
    game.drain_life(forge);
    game.steps(7);
    let grunts = Shop::spawned(&mut game, shop.grunt);
    let living = grunts
        .iter()
        .filter(|grunt| !game.entity(game.unit_entity(grunt.id)).contains::<Dead>());
    assert_eq!(living.count(), 2);

    // A snapshot of the depot marked a leader, which its spec does not make it, is refused at its
    // kept spawns; one whose living spawns name a unit that is none of its spawns, at them.
    let refusal = |game: &Match| {
        let (mut fresh, _) = scene();
        let players: Vec<Entity> = fresh
            .query_filtered::<Entity, With<StableId>>()
            .iter(&fresh)
            .collect();
        for player in players {
            fresh.despawn(player);
        }
        Release::refusal_into(game, &mut fresh)
    };
    let [depot] = <[StableId; 1]>::try_from(shop.depots(&mut game)).unwrap();
    let invalid = |ty| {
        Some(SnapshotError::Invalid {
            ty,
            id: Some(depot),
        })
    };
    let entity = game.unit_entity(depot);
    game.entity_mut(entity).insert(Leader);
    assert_eq!(refusal(&game), invalid("production.kept_spawns"));
    game.entity_mut(entity).remove::<Leader>();
    let mut living = game.part::<LivingSpawns>(depot).clone();
    let stranger = Spawn::of(shop.grunt, halves(-30, 0)).place(&mut game);
    let last = *living.iter().last().unwrap();
    living.remove(last);
    living.push(stranger);
    game.insert_parts(depot, living);
    assert_eq!(refusal(&game), invalid(LivingSpawns::NAME));
}

#[test]
fn a_keeper_that_goes_with_no_death_takes_its_spawns_and_a_spawn_that_does_comes_back() {
    // A depot that keeps two grunts of 10 life, each back 5 ticks after it is lost, and sells in
    // a tick, spawned whole (04-capabilities/production.md, A building may keep spawns).
    let scene = |game: Match| {
        let Building { mut game, shop, .. } = Building::of(game, Rules::of(Style::Alone));
        let spawns = SpawnSpec {
            unit_types: [shop.grunt].into(),
            count: NonZeroU8::new(2).unwrap(),
            replace: Ticks::new(5),
            led: false,
        };
        Shop::give(&mut game, shop.depot, spawns);
        Shop::give(&mut game, shop.grunt, Life::full(Num::int(10)));
        let sale = SellSpec {
            refund: Box::new([]),
            time: Ticks::new(1),
        };
        Shop::give(&mut game, shop.depot, sale);
        let depot = shop.hall(&mut game, halves(20, 0));
        (game, shop, depot)
    };
    let grunts = |game: &mut Match, shop: Shop| -> Vec<StableId> {
        let spawned = Shop::spawned(game, shop.grunt);
        spawned.iter().map(|spawn| spawn.id).collect()
    };

    // Sold in tick 0, its sale ends in tick 1: it goes with no death, and both spawns lose their
    // life, so tick 2's deaths hold them, in their order.
    let (mut game, shop, depot) = scene(ordering_match());
    let spawns = grunts(&mut game, shop);
    assert_eq!(spawns.len(), 2);
    Production::tick_ordering(&mut game, 0, depot, ProductionDirective::Sell);
    game.step();
    assert_eq!(game.entity_of(depot), None);
    assert!(game.resource::<Deaths>().is_empty());
    let lives: Vec<Num> = (spawns.iter())
        .map(|&id| game.part::<Life>(id).current())
        .collect();
    assert_eq!(lives, [Num::ZERO; 2]);
    game.step();
    let fallen: Vec<StableId> = (game.resource::<Deaths>().iter())
        .map(|death| death.fallen.id)
        .collect();
    assert_eq!(fallen, spawns);

    // A spawn whose timed life ends with tick 2 goes with no death: its keeper holds one spawn
    // from then, and sends the next in tick 2 + 5 = 7, not a tick before.
    let (mut game, shop, depot) = scene(scripted_shop_match_of(&ORDERING));
    let spawns = grunts(&mut game, shop);
    game.insert_parts(spawns[0], Lifespan::until(Tick::new(3)));
    let living = |game: &Match| -> Vec<StableId> {
        game.part::<LivingSpawns>(depot).iter().copied().collect()
    };
    game.steps(2);
    assert_eq!(living(&game), spawns);
    game.step();
    assert_eq!(living(&game), [spawns[1]]);
    assert!(game.resource::<Deaths>().is_empty());
    game.steps(4);
    assert_eq!(living(&game), [spawns[1]]);
    game.step();
    let back = grunts(&mut game, shop);
    assert_eq!(back.len(), 2);
    assert_eq!(living(&game), back);
}

#[test]
fn a_completed_site_keeps_its_spawns_brings_each_back_and_takes_them_as_it_dies() {
    // As in the first test, the depot's site completes in tick 10, and it keeps two grunts of 10
    // life that come back 5 ticks after each dies: both leave its exit in tick 10. One whose life
    // is taken dies in the next tick, 11, and comes back in tick 11 + 5 = 16, not a tick before,
    // and so in a match a snapshot of tick 11 restores. The depot's death in a tick takes its
    // spawns' life, so they die in the next, and none comes back.
    let scene = || {
        let building = Building::new(Rules::of(Style::Alone));
        let (mut game, shop) = (building.game, building.shop);
        let spec = ProducerSpec {
            queue: NonZeroU8::new(1).unwrap(),
            exit: FramePoint::new([Num::int(7) / Num::int(2), Num::HALF]),
            rally: None,
            gathers: false,
            free: Box::new([]),
            places: Box::new([]),
            doors: None,
        };
        Shop::give(&mut game, shop.depot, spec);
        let spawns = SpawnSpec {
            unit_types: [shop.grunt].into(),
            count: NonZeroU8::new(2).unwrap(),
            replace: Ticks::new(5),
            led: false,
        };
        Shop::give(&mut game, shop.depot, spawns);
        Shop::give(&mut game, shop.grunt, Life::full(Num::int(10)));
        Building {
            game,
            shop,
            yard: building.yard,
        }
    };
    let living = |game: &mut Match, shop: Shop| {
        let grunts = Shop::spawned(game, shop.grunt);
        grunts
            .iter()
            .filter(|grunt| game.part::<Life>(grunt.id).current() > Num::ZERO)
            .count()
    };
    let Building {
        mut game,
        shop,
        yard,
    } = scene();
    let builder = yard.builder(&mut game, halves(-20, 0), Team::new(0), 0);
    Production::build_at(&mut game, builder, 0, 0);
    for _ in 1..10 {
        game.step();
    }
    assert_eq!(living(&mut game, shop), 0);
    game.step();
    let grunts = Shop::spawned(&mut game, shop.grunt);
    assert_eq!(grunts.len(), 2);
    assert!(grunts.iter().all(|grunt| grunt.position == halves(7, 1)));
    game.drain_life(grunts[0].id);
    game.step();
    // The restored match loads the same books, its players left for the snapshot to bring.
    let mut restored = scene().game;
    let players: Vec<Entity> = restored
        .query_filtered::<Entity, With<StableId>>()
        .iter(&restored)
        .collect();
    for player in players {
        restored.despawn(player);
    }
    Release::restore_into(&game, &mut restored);
    for game in [&mut game, &mut restored] {
        for tick in 12..16 {
            assert_eq!(living(game, shop), 1, "tick {tick}");
            game.step();
        }
        assert_eq!(living(game, shop), 1);
        game.step();
        assert_eq!(living(game, shop), 2);
    }
    let [depot] = <[StableId; 1]>::try_from(shop.depots(&mut game)).unwrap();
    game.drain_life(depot);
    game.step();
    assert_eq!(living(&mut game, shop), 0);
    game.steps(10);
    assert_eq!(living(&mut game, shop), 0);
}

#[test]
fn a_leader_stands_at_its_spawns_centre_passes_them_its_orders_and_dies_with_the_last() {
    // A mob of no life, body or walk that leads three spawns of the grunt and the brute in turn,
    // each of 10 life and coming back 5 ticks after it dies, spawned whole at (0, 0) for player 0
    // (04-capabilities/production.md, A unit may lead its spawns): they spawn round its place,
    // grunt, brute, grunt, each its spawn, and it stands at their centre as each tick ends.
    let Building { mut game, shop, .. } = Building::new(Rules::of(Style::Alone));
    let core = UnitTypeCore::default();
    let mob = Units::load_type(&mut game, TypeScope::Mode, "mob", &core);
    let brute = Units::load_type(&mut game, TypeScope::Mode, "brute", &core);
    let form = BodyForm::new(BodyShape::circle(Num::HALF).unwrap(), Layer::FIRST);
    Shop::give(&mut game, brute, MoveStep::new(Num::ONE).unwrap());
    Shop::give(&mut game, brute, form);
    Shop::give(
        &mut game,
        brute,
        Walker::of_form(Some(form), false, Surfaces::FIRST).unwrap(),
    );
    for unit_type in [shop.grunt, brute] {
        Shop::give(&mut game, unit_type, Life::full(Num::int(10)));
    }
    let spawns = SpawnSpec {
        unit_types: [shop.grunt, brute].into(),
        count: NonZeroU8::new(3).unwrap(),
        replace: Ticks::new(5),
        led: true,
    };
    Shop::give(&mut game, mob, spawns);
    let owner = Owner::new(PlayerSlot::new(0));
    let leader = Spawn::of(mob, halves(0, 0))
        .team(Team::new(0))
        .parts(owner)
        .place(&mut game);
    assert!(game.try_part::<Leader>(leader).is_some());
    let living = |game: &Match| -> Vec<StableId> {
        game.part::<LivingSpawns>(leader).iter().copied().collect()
    };
    let first = living(&game);
    let types: Vec<UnitType> = first.iter().map(|&id| *game.part::<UnitType>(id)).collect();
    assert_eq!(types, [shop.grunt, brute, shop.grunt]);
    assert!(
        first
            .iter()
            .all(|&id| game.part::<SpawnOf>(id).spawner() == leader)
    );
    let centre = |game: &Match| {
        let spawns = living(game);
        let places = spawns.iter().map(|&id| game.part::<Position>(id).get());
        places.fold(Vec3::ZERO, |sum, at| sum + at) / Num::int(i64::try_from(spawns.len()).unwrap())
    };
    game.step();
    assert_eq!(game.part::<Position>(leader).get(), centre(&game));

    // An order to the mob to move to (10, 0) is each spawn's, and it stays the centre as they walk.
    let away = OrdersDirective::Move {
        to: GroundPoint {
            x: Num::int(10),
            z: Num::ZERO,
        },
    };
    let before = centre(&game);
    Production::tick_ordering(&mut game, 0, leader, away);
    assert!(
        first
            .iter()
            .all(|&id| game.try_part::<Destination>(id).is_some())
    );
    game.steps(3);
    assert!(centre(&game).x > before.x);
    assert_eq!(game.part::<Position>(leader).get(), centre(&game));

    // The brute it loses comes back 5 ticks later as the next in turn, the brute again, from the
    // cell nearest a living spawn; then the last of the three a grunt of team 1 kills, after the
    // others' life drains, kills the mob, by that grunt.
    game.drain_life(first[1]);
    game.step();
    assert_eq!(living(&game), [first[0], first[2]]);
    game.steps(5);
    let back = living(&game);
    assert_eq!(back.len(), 3);
    let new = back[2];
    assert_eq!(*game.part::<UnitType>(new), brute);
    let born = game.part::<SpawnPoint>(new).get();
    let near = [back[0], back[1]].map(|id| game.part::<Position>(id).get().distance(born));
    assert!(near.iter().any(|&far| far <= Num::int(2)), "{near:?}");
    let killer = Spawn::of(shop.grunt, halves(30, 30))
        .team(Team::new(1))
        .place(&mut game);
    game.drain_life(back[0]);
    game.drain_life(back[1]);
    game.step();
    assert_eq!(living(&game), [back[2]]);
    Combat::damage(
        &mut game,
        Some(killer),
        back[2],
        10,
        DamageCause::Effect {
            death: DeathKind::FIRST,
            allegiance: None,
        },
    );
    game.step();
    let deaths = game.resource::<Deaths>();
    let mob_death = deaths.iter().find(|death| death.fallen.id == leader);
    assert_eq!(mob_death.map(|death| death.killer), Some(Some(killer)));
    assert!(game.entity(game.unit_entity(leader)).contains::<Dead>());
}

#[test]
fn an_order_build_pays_and_places_its_site_as_it_applies_and_its_builder_walks_to_build_it() {
    // A builder at (−10, 0) builds at the origin as the order applies, in tick 0: it pays 15 gold
    // and the site spawns at 10 of its 100 life, 6.5 m from its range, and its order turns to the
    // site. It stands that tick, then walks a meter a tick round the site's box, which now
    // blocks its cells, and comes in range in tick 7, so the Mode stage adds a tick of progress;
    // with three more the site completes in tick 10, and the builder's order ends.
    let mut game = ordering_match();
    let shop = Shop::place(&mut game);
    let rules = Rules {
        start: BuildStart::Order,
        ..Rules::of(Style::Builder)
    };
    let yard = Yard::place(&mut game, shop, rules);
    let builder = yard.builder(&mut game, halves(-20, 0), Team::new(0), 0);
    Production::build_at(&mut game, builder, 0, 0);
    let [depot] = <[StableId; 1]>::try_from(shop.depots(&mut game)).unwrap();
    assert_eq!(shop.gold(&game), 85);
    assert_eq!(
        Production::site(&game, depot),
        (Num::int(10), Some(Num::ZERO))
    );
    assert_eq!(
        Production::order_of(&game, builder),
        Some(BuildTarget::Site(depot))
    );
    assert_eq!(game.part::<Position>(builder).get(), halves(-20, 0));
    // A build at a site, as a bot's search tests it: the builder's build goes on with the
    // depot's site, of its building and its player; another player's builder's does not, nor
    // does it with a unit that is no site.
    let other = yard.builder(&mut game, halves(-20, -10), Team::new(1), 1);
    let mut places = SystemState::<BuildPlaces<'_, '_, ServerForm>>::new(&mut game);
    let places = places.get(&game).unwrap();
    assert!(places.takes_site(builder, 0, depot));
    assert!(!places.takes_site(other, 0, depot));
    assert!(!places.takes_site(builder, 0, builder));
    for tick in 1..10 {
        game.step();
        let progress = (tick >= 7).then(|| Num::int(tick - 6));
        assert_eq!(
            Production::site(&game, depot).1,
            progress.or(Some(Num::ZERO)),
            "tick {tick}"
        );
    }
    game.step();
    assert_eq!(
        Production::site(&game, depot),
        (Num::int(100), None),
        "tick 10"
    );
    assert_eq!(Production::order_of(&game, builder), None);
    assert_eq!(shop.gold(&game), 85);

    // A mode of no life pool, as one of no combat, holds no book of lives: its site spawns of no
    // life, and grows as any other.
    game.remove_resource::<ById<UnitType, Life>>();
    let lifeless = yard.builder(&mut game, halves(0, 20), Team::new(0), 0);
    Production::build_at(&mut game, lifeless, 0, 15);
    let depots = shop.depots(&mut game);
    assert_eq!((depots.len(), shop.gold(&game)), (2, 70));
    assert!(game.try_part::<Life>(depots[1]).is_none());

    // A build whose box runs past the bounds is refused as its order applies: it ends, pays
    // nothing and places nothing.
    let builder = yard.builder(&mut game, halves(-20, 10), Team::new(0), 0);
    Production::build_at(&mut game, builder, 19, 5);
    assert_eq!(Production::order_of(&game, builder), None);
    assert_eq!((shop.depots(&mut game).len(), shop.gold(&game)), (2, 70));
}

#[test]
fn a_build_whose_player_keeps_its_cooldown_cools_for_each_of_its_builders_and_its_life_ends() {
    // A build of a cooldown of 30 ticks that its player keeps, whose building lives 40 ticks:
    // player 0's first builder builds as its order applies in tick 0, and its second's order at
    // another point in tick 1 ends with nothing placed, the player's cooldown on to tick 30; in
    // tick 30 the second builds (04-capabilities/production.md, A power that constructs is a
    // build). The first building dies in tick 0 + 40, the second lives on to its tick 70
    // (04-capabilities/production.md, A start becomes its tunnel).
    let mut game = ordering_match();
    let shop = Shop::place(&mut game);
    let rules = Rules {
        start: BuildStart::Order,
        cooldown: Ticks::new(30),
        life: Some(Ticks::new(40)),
        ..Rules::of(Style::Builder)
    };
    let yard = Yard::place(&mut game, shop, rules);
    ActionBook::amend(&mut game, |_, book| {
        book.keep_on_player(yard.build, yard.build);
    });
    let player = game.player_entity(PlayerSlot::new(0)).unwrap();
    game.entity_mut(player).insert(PlayerCooldowns::default());
    let [first, second] =
        [-10, 10].map(|z| yard.builder(&mut game, halves(-20, z), Team::new(0), 0));
    Production::build_at(&mut game, first, 0, -10);
    assert_eq!(shop.depots(&mut game).len(), 1);
    let held = |game: &Match| {
        game.get::<PlayerCooldowns>(player)
            .unwrap()
            .ready_at(yard.build)
    };
    assert_eq!(held(&game), Tick::new(30));
    Production::build_at(&mut game, second, 0, 10);
    assert_eq!(Production::order_of(&game, second), None);
    assert_eq!((shop.depots(&mut game).len(), shop.gold(&game)), (1, 85));
    game.run_until(30);
    Production::build_at(&mut game, second, 0, 10);
    let depots = <[StableId; 2]>::try_from(shop.depots(&mut game)).unwrap();
    assert_eq!(shop.gold(&game), 70);
    assert_eq!(held(&game), Tick::new(60));
    let dead =
        |game: &Match| depots.map(|depot| game.entity(game.unit_entity(depot)).contains::<Dead>());
    game.run_until(40);
    assert_eq!(dead(&game), [false, false]);
    game.step();
    assert_eq!(dead(&game), [true, false]);
}

#[test]
fn each_style_grows_its_site_at_the_rate_of_its_builders_by_tick() {
    // A builder at (−3, 0), in range of the depot at the origin, starts it in tick 0; a second at
    // (3, 0), in range too, is ordered to the site in tick 1. Each Mode stage adds the style's
    // rate to the progress, toward 4: `alone` 1 with no builder, the second refused, as the site
    // takes none; `builder` 1, the second refused, as the site has one; `builders`, of rates 1
    // and 1.5, 1 with one, then 1.5 with two, 2.5 after tick 1, and 4 after tick 2, which
    // completes it and ends both orders.
    let one = Num::ONE;
    let rates = [one, one + Num::HALF];
    let cases = [
        (
            Style::Alone,
            [Some(one), Some(one * 2), Some(one * 3), None],
        ),
        (
            Style::Builder,
            [Some(one), Some(one * 2), Some(one * 3), None],
        ),
        (
            Style::Builders(&rates),
            [Some(one), Some(Num::HALF * 5), None, None],
        ),
    ];
    for (style, progress) in cases {
        let Building {
            mut game,
            shop,
            yard,
        } = Building::new(Rules::of(style));
        let first = yard.builder(&mut game, halves(-6, 0), Team::new(0), 0);
        let second = yard.builder(&mut game, halves(6, 0), Team::new(0), 0);
        Production::build_at(&mut game, first, 0, 0);
        let [depot] = <[StableId; 1]>::try_from(shop.depots(&mut game)).unwrap();
        let mut seen = vec![Production::site(&game, depot).1];
        Production::tick_ordering(&mut game, 0, second, at_site(depot));
        seen.push(Production::site(&game, depot).1);
        let joined = Production::order_of(&game, second);
        for _ in 2..4 {
            game.step();
            seen.push(Production::site(&game, depot).1);
        }
        assert_eq!(seen, progress, "{style:?}");
        let builds = matches!(style, Style::Builders(_));
        assert_eq!(
            joined,
            builds.then_some(BuildTarget::Site(depot)),
            "{style:?}"
        );
        assert_eq!(Production::order_of(&game, second), None, "{style:?}");
        assert_eq!(Production::site(&game, depot).0, Num::int(100), "{style:?}");
    }
}

#[test]
fn a_site_grows_at_its_players_power_from_the_tick_after_it_changes() {
    // An `alone` site of 4 ticks, of player 0, which gives and takes no power under Zero Hour's
    // speed: a share of 0, at least 0.5, 8 ticks, 4 / 8 = 0.5 a tick. A forge that gives 5 joins
    // player 0 after two ticks, half way; its power counts as the next tick ends, so that tick
    // still grows 0.5, and each after 1, to 4 in two more and a half: 1.5, 2.5, 3.5, then 4.
    let Building {
        mut game,
        shop,
        yard,
    } = Building::new(Rules::of(Style::Alone));
    let power = Stat::named("power").unwrap();
    Stats::load_rules(&mut game, &BTreeMap::from([(power, StatRule::default())]));
    Stats::give_type_stats(&mut game, shop.forge, &[Num::int(5)]);
    let speed = PowerSpeedData {
        penalty: Share::ALL,
        min: share("0.5"),
        max: share("0.8"),
        empty: EmptyPower::None,
        slows: vec![ActionKind::Build],
    };
    Production::slow_by_power(&mut game, StatId::new(0), &speed);
    let builder = yard.builder(&mut game, halves(-6, 0), Team::new(0), 0);
    Production::build_at(&mut game, builder, 0, 0);
    let [depot] = <[StableId; 1]>::try_from(shop.depots(&mut game)).unwrap();
    let mut seen = vec![Production::site(&game, depot).1];
    game.step();
    seen.push(Production::site(&game, depot).1);
    Production::owned(&mut game, shop.forge, PlayerSlot::new(0));
    for _ in 0..3 {
        game.step();
        seen.push(Production::site(&game, depot).1);
    }
    let half = |halves: i64| Some(Num::HALF * Num::int(halves));
    assert_eq!(seen, [half(1), half(2), half(3), half(5), half(7)]);
    game.step();
    assert_eq!(Production::site(&game, depot), (Num::int(100), None));
}

#[test]
fn a_build_at_a_site_its_player_does_not_see_does_nothing() {
    // With a vision grid, the second builder's order to the site the first placed in tick 0 is
    // ignored while no team sees the site, and joins it once team 0 does.
    let rates = [Num::ONE, Num::ONE];
    let Building {
        mut game,
        shop,
        yard,
    } = Building::new(Rules::of(Style::Builders(&rates)));
    let first = yard.builder(&mut game, halves(-6, 0), Team::new(0), 0);
    let second = yard.builder(&mut game, halves(6, 0), Team::new(0), 0);
    Production::build_at(&mut game, first, 0, 0);
    let [depot] = <[StableId; 1]>::try_from(shop.depots(&mut game)).unwrap();
    Vision::fog_grid(&mut game, 1);
    for (seers, joined) in [
        (TeamSet::NONE, None),
        (TeamSet::of(Team::new(0)), Some(BuildTarget::Site(depot))),
    ] {
        game.insert_parts(depot, SeenBy::new(seers));
        Production::tick_ordering(&mut game, 0, second, at_site(depot));
        assert_eq!(Production::order_of(&game, second), joined, "{seers:?}");
    }
}

#[test]
fn a_build_at_a_point_its_team_does_not_see_is_refused() {
    // With vision, a build needs its point in a cell its builder's team saw in the last Vision
    // stage, as Zero Hour refuses a point under shroud. A builder at (−3, 0) of no sight sees no
    // cell: its build at the origin ends, pays nothing and places nothing. One of 4 m of sight
    // sees the origin's cell, whose center (0.5, 0.5) lies √(3.5² + 0.5²) ≈ 3.54 m off: it places
    // its site, and pays 15 of its 100 gold. One of no sight whose player the mode plays places it
    // too, as a computer side builds unseen (04-capabilities/production.md, A side the mode plays
    // places unseen).
    let mut declared = ORDERING.to_vec();
    declared.push(Capability::Vision);
    let cases = [
        (None, false, 0, 100),
        (Some(4), false, 1, 85),
        (None, true, 1, 85),
    ];
    for (sight, played, depots, gold) in cases {
        let mut game = shop_match_of(&declared);
        let shop = Shop::place(&mut game);
        let yard = Yard::place(&mut game, shop, Rules::of(Style::Alone));
        let bounds = Bounds::new([Num::int(-20); 2], [Num::int(20); 2]).unwrap();
        Vision::load_grid(&mut game, Grid::new(Num::ONE, bounds).unwrap(), &[], 3);
        if let Some(range) = sight {
            let sight = Sight::new(Num::int(range)).unwrap();
            Units::give_type(&mut game, yard.builder, sight);
        }
        if played {
            game.insert_parts(StableId::of_player(PlayerSlot::new(0)), ModePlays);
        }
        let builder = yard.builder(&mut game, halves(-6, 0), Team::new(0), 0);
        Production::build_at(&mut game, builder, 0, 0);
        let placed = (shop.depots(&mut game).len(), shop.gold(&game));
        assert_eq!(placed, (depots, gold), "{sight:?} {played}");
    }
}

#[test]
fn a_builder_that_leaves_stops_its_site_and_one_that_comes_back_goes_on() {
    // A `builder` site, of a builder at (−3, 0), progresses 1 in tick 0. In tick 1 the builder
    // walks off to (−10, 0), a meter a tick: no builder, no progress. In tick 3, at (−5, 0), it is
    // ordered back, toward the open cell (−2.5, −0.5) by the box's nearest point, which is on the
    // box; it comes into range as tick 4's move ends, so that tick's Mode stage counts it: 2, 3,
    // then 4, which completes the site in tick 6.
    let Building {
        mut game,
        shop,
        yard,
    } = Building::new(Rules::of(Style::Builder));
    let builder = yard.builder(&mut game, halves(-6, 0), Team::new(0), 0);
    Production::build_at(&mut game, builder, 0, 0);
    let [depot] = <[StableId; 1]>::try_from(shop.depots(&mut game)).unwrap();
    let away = OrdersDirective::Move {
        to: GroundPoint {
            x: Num::int(-10),
            z: Num::ZERO,
        },
    };
    Production::tick_ordering(&mut game, 0, builder, away);
    assert_eq!(Production::order_of(&game, builder), None);
    // A tick of no builder writes neither the site's progress nor its life.
    let site = game.unit_entity(depot);
    let written = |game: &Match| {
        let unit = game.entity(site);
        let progress = unit.get_ref::<SiteProgress>().unwrap().last_changed();
        (progress, unit.get_ref::<Life>().unwrap().last_changed())
    };
    let before = written(&game);
    game.step();
    assert_eq!(written(&game), before);
    assert_eq!(game.part::<Position>(builder).get(), halves(-10, 0));
    Production::tick_ordering(&mut game, 0, builder, at_site(depot));
    let mut seen = Vec::new();
    for _ in 4..=7 {
        game.step();
        seen.push(Production::site(&game, depot).1);
    }
    let one = Num::ONE;
    assert_eq!(seen, [Some(one * 2), Some(one * 3), None, None]);
    assert_eq!(Production::order_of(&game, builder), None);
}

#[test]
fn a_sites_life_ends_its_gain_above_its_start_less_the_damage_it_took() {
    // An `alone` site starts at 10 of 100 and gains 90 over 4 ticks: 32.5 after tick 0, 55 after
    // tick 1, when it takes 30, to 25; 47.5, then 70 as it completes in tick 3: 10 + 90 − 30.
    let Building {
        mut game,
        shop,
        yard,
    } = Building::new(Rules::of(Style::Alone));
    let builder = yard.builder(&mut game, halves(-6, 0), Team::new(0), 0);
    Production::build_at(&mut game, builder, 0, 0);
    let [depot] = <[StableId; 1]>::try_from(shop.depots(&mut game)).unwrap();
    game.step();
    assert_eq!(Production::site(&game, depot).0, Num::int(55));
    game.part_mut::<Life>(depot).take(Num::int(30));
    game.step();
    assert_eq!(
        Production::site(&game, depot),
        (Num::HALF * 95, Some(Num::int(3)))
    );
    game.step();
    assert_eq!(Production::site(&game, depot), (Num::int(70), None));
}

#[test]
fn a_cancel_refunds_its_share_rounded_down_a_site_sells_nothing_and_one_that_dies_refunds_nothing()
{
    // The build paid 15 of 100 gold. A sale of the site, of a depot that sells, does nothing.
    // Player 1's cancel does nothing; player 0's gives back 0.5 of 15, 7.5 rounded down to 7, and
    // despawns the site.
    let Building {
        mut game,
        shop,
        yard,
    } = Building::new(Rules::of(Style::Alone));
    let sale = SellSpec {
        refund: Box::new([]),
        time: Ticks::new(1),
    };
    Shop::give(&mut game, shop.depot, sale);
    let builder = yard.builder(&mut game, halves(-6, 0), Team::new(0), 0);
    Production::build_at(&mut game, builder, 0, 0);
    let [depot] = <[StableId; 1]>::try_from(shop.depots(&mut game)).unwrap();
    assert_eq!(shop.gold(&game), 85);
    Production::tick_ordering(&mut game, 0, depot, ProductionDirective::Sell);
    assert_eq!(game.try_part::<Sold>(depot), None);
    let no_sale = [(Some(depot), ProductionDropCause::NoSale, true)];
    assert_eq!(production_drops(&game), no_sale);
    Production::tick_ordering(&mut game, 1, depot, ProductionDirective::CancelBuild);
    assert!(game.try_part::<Site>(depot).is_some());
    let no_unit = [(None, ProductionDropCause::NoUnit, true)];
    assert_eq!(production_drops(&game), no_unit);
    // Two cancels of one tick: the first takes the site, and the second finds none.
    let cancel = ProductionDirective::CancelBuild;
    Production::give_orders(&mut game, 0, &[(depot, cancel), (depot, cancel)]);
    assert_eq!(shop.gold(&game), 92);
    let no_site = [(Some(depot), ProductionDropCause::NoSite, true)];
    assert_eq!(production_drops(&game), no_site);
    let index = game.resource::<EntityIndex>();
    assert_eq!(index.get(depot), None);

    // A site that dies stops, gives nothing back, and takes no cancel: it stands, dead, with no
    // refund.
    let Building {
        mut game,
        shop,
        yard,
    } = Building::new(Rules::of(Style::Alone));
    let builder = yard.builder(&mut game, halves(-6, 0), Team::new(0), 0);
    Production::build_at(&mut game, builder, 0, 0);
    let [depot] = <[StableId; 1]>::try_from(shop.depots(&mut game)).unwrap();
    game.insert_parts(depot, Dead);
    game.steps(4);
    assert_eq!(
        (shop.gold(&game), Production::site(&game, depot).1),
        (85, Some(Num::ONE))
    );
    Production::tick_ordering(&mut game, 0, depot, ProductionDirective::CancelBuild);
    assert_eq!(
        (shop.gold(&game), Production::site(&game, depot).1),
        (85, Some(Num::ONE))
    );
    let no_site = [(Some(depot), ProductionDropCause::NoSite, true)];
    assert_eq!(production_drops(&game), no_site);

    // A player whose `thrift` takes half off its every build's cost pays 15 at half, 7.5 rounded
    // down to 7, and a cancel gives back half of the 7 it paid, 3.5 rounded down to 3.
    let Building {
        mut game,
        shop,
        yard,
    } = Building::new(Rules::of(Style::Alone));
    let cost_scale = Stat::Engine(EngineStat::CostScale);
    Stats::load_rules(
        &mut game,
        &BTreeMap::from([(cost_scale.clone(), StatRule::default())]),
    );
    let half_off = StatChange {
        op: StatOp::Add,
        value: Number::from(-Num::HALF),
    };
    let thrift = ModifierData {
        stats: BTreeMap::from([(cost_scale, half_off)]),
        ..ModifierData::default()
    };
    Stats::load_modifier(&mut game, PackageIndex::MODE, "thrift", &thrift, None);
    let mut held = PlayerModifiers::default();
    held.add(Stats::modifier(&game, PackageIndex::MODE, "thrift").unwrap());
    let player = game.player_entity(PlayerSlot::new(0)).unwrap();
    game.entity_mut(player).insert(held);
    let builder = yard.builder(&mut game, halves(-6, 0), Team::new(0), 0);
    Production::build_at(&mut game, builder, 0, 0);
    let [depot] = <[StableId; 1]>::try_from(shop.depots(&mut game)).unwrap();
    assert_eq!(shop.gold(&game), 93);
    Production::tick_ordering(&mut game, 0, depot, ProductionDirective::CancelBuild);
    assert_eq!(shop.gold(&game), 96);
}

/// A placement the rules refuse: its name, the rules, a change to the match before the build, and
/// the site's x, in meters.
type Case<'r> = (&'static str, Rules<'r>, Option<fn(&mut Match)>, i64);

#[test]
fn a_placement_refuses_walls_static_bodies_seen_enemies_the_bounds_and_its_rules() {
    // Each case's build at the origin, its box from (−2, −1) to (2, 1), by a builder in range at
    // (−3, 0), is checked as its order applies in tick 0: a refused one ends, pays nothing and
    // places nothing. Its control, the same yard without what refuses it, places its site.
    let wall = Wall {
        layer: Layer::FIRST,
        surface: None,
        area: Polygon::new([[-1, -1], [1, -1], [1, 1], [-1, 1]].map(|point| point.map(Num::int)))
            .unwrap(),
    };
    let rule = |relation| PlacementCheck {
        filter: Filter::of_release_relations(relation),
        distance: Distance::new(Num::int(2)).unwrap(),
    };
    let cases: [Case<'_>; 6] = [
        (
            "wall",
            Rules {
                walls: vec![wall],
                ..Rules::of(Style::Alone)
            },
            None,
            0,
        ),
        (
            "static body",
            Rules::of(Style::Alone),
            Some(|game: &mut Match| {
                let body = BodyForm::new(BodyShape::circle(Num::ONE).unwrap(), Layer::FIRST);
                Navigation::walker_at(game, halves(2, 0))
                    .team(Team::new(2))
                    .body(body)
                    .place(game);
            }),
            0,
        ),
        (
            "seen enemy",
            Rules::of(Style::Alone),
            Some(|game: &mut Match| {
                Production::yard_walker(game, halves(1, 1), Team::new(1), None);
            }),
            0,
        ),
        ("bounds", Rules::of(Style::Alone), None, 19),
        (
            "near no enemy",
            Rules {
                near: vec![rule(RelationSet::Enemies)],
                ..Rules::of(Style::Alone)
            },
            None,
            0,
        ),
        (
            "away from no ally",
            Rules {
                away: vec![rule(RelationSet::Allies)],
                ..Rules::of(Style::Alone)
            },
            None,
            0,
        ),
    ];
    for (case, rules, add, x) in cases {
        let Building {
            mut game,
            shop,
            yard,
        } = Building::new(rules);
        if let Some(add) = add {
            add(&mut game);
        }
        let builder = yard.builder(
            &mut game,
            Vec3::new(Num::int(x - 3), Num::ZERO, Num::ZERO),
            Team::new(0),
            0,
        );
        Production::build_at(&mut game, builder, x, 0);
        assert_eq!(
            (shop.depots(&mut game), shop.gold(&game)),
            (vec![], 100),
            "{case}"
        );
        assert_eq!(Production::order_of(&game, builder), None, "{case}");
    }
    // The control: the plain yard.
    let Building {
        mut game,
        shop,
        yard,
    } = Building::new(Rules::of(Style::Alone));
    let builder = yard.builder(&mut game, halves(-6, 0), Team::new(0), 0);
    Production::build_at(&mut game, builder, 0, 0);
    assert_eq!((shop.depots(&mut game).len(), shop.gold(&game)), (1, 85));
    // A static body a build clears, an enemy's under the box and a friend's beside it: the build
    // passes over the first, as Zero Hour's fences are `CLEARED_BY_BUILD`, removes it as its site
    // spawns, and leaves the second, which its box does not reach. So it does with two dead bodies
    // that are ground of their remains, and it leaves a dead unit of no remains under it, which
    // may live again.
    let Building {
        mut game,
        shop,
        yard,
    } = Building::new(Rules::of(Style::Alone));
    let fence = |game: &mut Match, at, team| {
        let body = BodyForm::new(BodyShape::circle(Num::ONE).unwrap(), Layer::FIRST);
        let fence = Navigation::walker_at(game, at)
            .team(team)
            .body(body)
            .place(game);
        Units::hold_properties(game, fence, TagProperties::default().with_cleared());
        fence
    };
    let under = fence(&mut game, halves(2, 0), Team::new(2));
    let beside = fence(&mut game, halves(0, 8), Team::new(0));
    let dead = |game: &mut Match, at| {
        let body = BodyForm::new(BodyShape::circle(Num::ONE).unwrap(), Layer::FIRST);
        let dead = Navigation::walker_at(game, at)
            .team(Team::new(2))
            .body(body)
            .place(game);
        game.insert_parts(dead, Dead);
        dead
    };
    let remains = [halves(-2, 0), halves(0, 8)].map(|at| dead(&mut game, at));
    for id in remains {
        game.insert_parts(id, Remains(Surface::FIRST));
    }
    let fallen = dead(&mut game, halves(0, 0));
    let builder = yard.builder(&mut game, halves(-6, 0), Team::new(0), 0);
    Production::build_at(&mut game, builder, 0, 0);
    assert_eq!((shop.depots(&mut game).len(), shop.gold(&game)), (1, 85));
    let kept =
        [under, beside, remains[0], remains[1], fallen].map(|id| game.entity_of(id).is_some());
    assert_eq!(kept, [false, true, false, true, true]);
    // An enemy at (0, 3), its edge 1.5 m from the box's, within the rules' 2 m: a rule reads it
    // only when team 0 sees it. So the near rule passes and the away rule refuses by the seen
    // enemy alone, and the hidden one, seen by its own team, is as no enemy.
    let near = || Rules {
        near: vec![rule(RelationSet::Enemies)],
        ..Rules::of(Style::Alone)
    };
    let away = || Rules {
        away: vec![rule(RelationSet::Enemies)],
        ..Rules::of(Style::Alone)
    };
    let (seen, hidden) = (TeamSet::of(Team::new(0)), TeamSet::of(Team::new(1)));
    for (case, rules, seers, depots) in [
        ("near, seen", near(), seen, 1),
        ("near, hidden", near(), hidden, 0),
        ("away, seen", away(), seen, 0),
        ("away, hidden", away(), hidden, 1),
    ] {
        let Building {
            mut game,
            shop,
            yard,
        } = Building::new(rules);
        let form = BodyForm::new(BodyShape::circle(Num::HALF).unwrap(), Layer::FIRST);
        let enemy = Navigation::walker_at(&mut game, halves(0, 6))
            .team(Team::new(1))
            .body(form)
            .place(&mut game);
        game.insert_parts(enemy, SeenBy::new(seers));
        let builder = yard.builder(&mut game, halves(-6, 0), Team::new(0), 0);
        Production::build_at(&mut game, builder, 0, 0);
        assert_eq!(shop.depots(&mut game).len(), depots, "{case}");
    }
}

#[test]
fn a_place_search_takes_the_nearest_point_of_its_grid_where_its_build_passes() {
    // The depot's box, 4 by 2 m, unturned covers (x − 2, z − 1) to (x + 2, z + 1) at (x, z), and
    // turned 90 degrees (x − 1, z − 2) to (x + 1, z + 2). The search starts at the origin on a 1 m
    // grid, by square distance, then by angle from +x toward −z: (0, 0); (1, 0), (0, −1), (−1, 0),
    // (0, 1); (1, −1) ...; (2, 0), (0, −2), (−2, 0), (0, 2).
    // A tick runs first, in which the unit grid takes the units the case placed.
    let search = |game: &mut Match, builder, steps, angle| {
        game.step();
        let mut places = SystemState::<BuildPlaces<'_, '_, ServerForm>>::new(game);
        places.get(game).unwrap().nearest(PlaceSearch {
            builder,
            slot: 0,
            near: GroundPoint::new(Num::ZERO, Num::ZERO),
            reach: GridReach::new(Num::ONE, steps).unwrap(),
            angle: Num::int(angle),
        })
    };
    let point = |x: i64, z: i64| Some(GroundPoint::new(Num::int(x), Num::int(z)));
    // A wall of (−1, −1) to (1, 1): the unturned box leaves it at |x| = 3 or |z| = 2, so (2, 0)
    // fails and (0, −2) passes; the turned one at |x| = 2, so (2, 0) passes; within 1 step, none.
    let wall = Wall {
        layer: Layer::FIRST,
        surface: None,
        area: Polygon::new([[-1, -1], [1, -1], [1, 1], [-1, 1]].map(|point| point.map(Num::int)))
            .unwrap(),
    };
    let Building { mut game, yard, .. } = Building::new(Rules {
        walls: vec![wall],
        ..Rules::of(Style::Alone)
    });
    let builder = yard.builder(&mut game, halves(-12, 0), Team::new(0), 0);
    assert_eq!(search(&mut game, builder, 8, 0), point(0, -2));
    assert_eq!(search(&mut game, builder, 8, 90), point(2, 0));
    assert_eq!(search(&mut game, builder, 1, 0), None);
    // With nothing there, the origin; a seen enemy's walker of a half meter at (0.5, 0.5) holds
    // the box off until it only touches it, at (0, −1); one its own team alone sees, none.
    let Building {
        mut game,
        yard,
        shop,
    } = Building::new(Rules::of(Style::Alone));
    let builder = yard.builder(&mut game, halves(-12, 0), Team::new(0), 0);
    assert_eq!(search(&mut game, builder, 8, 0), point(0, 0));
    // The builder may start its build of 15 gold with its player's 100, its player affording it;
    // with 14 it may start it whatever its cost, its player short of it.
    let may_start = |game: &mut Match| {
        let now = game.resource::<SimTick>().end();
        let mut checks = SystemState::<StartChecks<'_, '_>>::new(game);
        checks.get(game).unwrap().may_start(builder, 0, now)
    };
    assert_eq!(may_start(&mut game), Some(StartCost::Afforded));
    let mut held = game.player_resources_mut(PlayerSlot::new(0)).unwrap();
    held.pay(&[ResourceAmount {
        resource: shop.gold,
        amount: 86,
    }]);
    assert_eq!(may_start(&mut game), Some(StartCost::Short));
    for (seen, found) in [
        (TeamSet::of(Team::new(0)), point(0, -1)),
        (TeamSet::of(Team::new(1)), point(0, 0)),
    ] {
        let Building { mut game, yard, .. } = Building::new(Rules::of(Style::Alone));
        Production::yard_walker(&mut game, halves(1, 1), Team::new(1), Some(seen));
        let builder = yard.builder(&mut game, halves(-12, 0), Team::new(0), 0);
        assert_eq!(search(&mut game, builder, 8, 0), found, "{seen:?}");
    }
    // A static body, a circle of 1 m at (1, 0), leaves the unturned box at (0, −2), where it
    // touches its lowest point.
    let Building { mut game, yard, .. } = Building::new(Rules::of(Style::Alone));
    let body = BodyForm::new(BodyShape::circle(Num::ONE).unwrap(), Layer::FIRST);
    Navigation::walker_at(&mut game, halves(2, 0))
        .team(Team::new(2))
        .body(body)
        .place(&mut game);
    let builder = yard.builder(&mut game, halves(-12, 0), Team::new(0), 0);
    assert_eq!(search(&mut game, builder, 8, 0), point(0, -2));
}

#[test]
fn a_round_building_places_by_its_circle_and_its_builder_walks_to_its_edge() {
    // A depot of a circle of 2 m, built at the origin by a builder at (−3, 0) unless the case
    // names another x, in range of its edge at x = −2. A wall from x = 2 touches it and one a bit
    // nearer refuses it; a static body of 1 m centered at (3, 0) touches it and one at (2.5, 0)
    // refuses it; at x = 18 it reaches the bound at 20, and at x = 19 it passes it.
    let round = || Rules {
        form: BodyForm::new(BodyShape::circle(Num::int(2)).unwrap(), Layer::FIRST),
        ..Rules::of(Style::Alone)
    };
    let wall = |from: Num| Rules {
        walls: vec![Wall {
            layer: Layer::FIRST,
            surface: None,
            area: Polygon::new([
                [from, -Num::ONE],
                [Num::int(4), -Num::ONE],
                [Num::int(4), Num::ONE],
                [from, Num::ONE],
            ])
            .unwrap(),
        }],
        ..round()
    };
    let two = Num::int(2);
    // Each case's rules, the x of its static body in halves of a meter, if one, its build's x,
    // and the depots it places.
    let cases: [(&str, Rules<'_>, Option<i64>, i64, usize); 7] = [
        ("clear", round(), None, 0, 1),
        ("touching wall", wall(two), None, 0, 1),
        ("wall", wall(two - Num::EPSILON), None, 0, 0),
        ("touching body", round(), Some(6), 0, 1),
        ("body", round(), Some(5), 0, 0),
        ("at the bound", round(), None, 18, 1),
        ("past the bound", round(), None, 19, 0),
    ];
    for (case, rules, body, x, placed) in cases {
        let Building {
            mut game,
            shop,
            yard,
        } = Building::new(rules);
        if let Some(body) = body {
            Navigation::walker_at(&mut game, halves(body, 0))
                .team(Team::new(2))
                .body(BodyForm::new(
                    BodyShape::circle(Num::ONE).unwrap(),
                    Layer::FIRST,
                ))
                .place(&mut game);
        }
        let from = Vec3::new(Num::int(x - 3), Num::ZERO, Num::ZERO);
        let builder = yard.builder(&mut game, from, Team::new(0), 0);
        Production::build_at(&mut game, builder, x, 0);
        assert_eq!(shop.depots(&mut game).len(), placed, "{case}");
    }

    // From (−10, 0) its builder walks a meter a tick toward the circle's nearest point, (−2, 0),
    // and stands in range at x = −3 as tick 7 begins, as it does for a box of that edge.
    let Building {
        mut game,
        shop,
        yard,
    } = Building::new(round());
    let builder = yard.builder(&mut game, halves(-20, 0), Team::new(0), 0);
    Production::build_at(&mut game, builder, 0, 0);
    for _ in 1..7 {
        assert_eq!(shop.depots(&mut game), vec![]);
        game.step();
    }
    game.step();
    assert_eq!(shop.depots(&mut game).len(), 1);
    assert_eq!(game.part::<Position>(builder).get(), halves(-6, 0));

    // A friendly walker at (0.5, 1.5) in the circle goes to the nearest cell clear of it, (0.5,
    // 2.5), its center √6.5 m from the origin, past the 2.5 m of the two radii.
    let Building {
        mut game,
        shop,
        yard,
    } = Building::new(round());
    let pressed = Production::yard_walker(&mut game, halves(1, 3), Team::new(0), None);
    let builder = yard.builder(&mut game, halves(-6, 0), Team::new(0), 0);
    Production::build_at(&mut game, builder, 0, 0);
    assert_eq!(shop.depots(&mut game).len(), 1);
    assert_eq!(game.part::<Position>(pressed).get(), halves(1, 5));
}

#[test]
fn walkers_in_the_box_move_out_to_the_nearest_open_cell_and_a_hidden_enemy_does_not_refuse() {
    // A hidden enemy at (0.5, 0.5), seen by its own team alone, and a friendly walker at
    // (−0.5, −0.5), both in the box from (−2, −1) to (2, 1). The build passes, and each goes to
    // the nearest cell a walker of a half meter stands in, its center 0.5 m from the box: (0.5,
    // 1.5) and (−0.5, −1.5), a meter off each.
    let Building {
        mut game,
        shop,
        yard,
    } = Building::new(Rules::of(Style::Alone));
    let hidden = Production::yard_walker(
        &mut game,
        halves(1, 1),
        Team::new(1),
        Some(TeamSet::of(Team::new(1))),
    );
    let friend = Production::yard_walker(&mut game, halves(-1, -1), Team::new(0), None);
    let builder = yard.builder(&mut game, halves(-6, 0), Team::new(0), 0);
    Production::build_at(&mut game, builder, 0, 0);
    assert_eq!(shop.depots(&mut game).len(), 1);
    let at = |id| game.part::<Position>(id).get();
    assert_eq!([at(hidden), at(friend)], [halves(1, 3), halves(-1, -3)]);

    // A builder whose player the mode plays sees the hidden enemy, which refuses its build: it
    // places nothing and pays nothing (04-capabilities/production.md, A side the mode plays
    // places unseen).
    let Building {
        mut game,
        shop,
        yard,
    } = Building::new(Rules::of(Style::Alone));
    let hidden = Production::yard_walker(
        &mut game,
        halves(1, 1),
        Team::new(1),
        Some(TeamSet::of(Team::new(1))),
    );
    game.insert_parts(StableId::of_player(PlayerSlot::new(0)), ModePlays);
    let builder = yard.builder(&mut game, halves(-6, 0), Team::new(0), 0);
    Production::build_at(&mut game, builder, 0, 0);
    assert_eq!((shop.depots(&mut game), shop.gold(&game)), (vec![], 100));
    assert_eq!(game.part::<Position>(hidden).get(), halves(1, 1));

    // On a predicting client, an enemy walker in the box that it holds as the server sent it
    // refuses, though no team's vision sees it, which passes on the server, as the hidden enemy
    // above: the client holds what its team sees, where the server last had it.
    let mut game = Match::builder(&ORDERING).role(Role::Client).build();
    let shop = Shop::place(&mut game);
    let yard = Yard::place(&mut game, shop, Rules::of(Style::Alone));
    let seen = Some(TeamSet::NONE);
    let enemy = Production::yard_walker(&mut game, halves(1, 1), Team::new(1), seen);
    game.insert_parts(enemy, Unpredicted);
    let builder = yard.builder(&mut game, halves(-6, 0), Team::new(0), 0);
    Production::build_at(&mut game, builder, 0, 0);
    assert_eq!((shop.depots(&mut game), shop.gold(&game)), (vec![], 100));
    assert_eq!(Production::order_of(&game, builder), None);

    // With no enemy in its box, the client's build starts, as the server's above places its
    // depot, and pays and spawns nothing, though the test's world holds a spawner: the site and
    // the gold are the server's. Its order ends, so it starts once; the server's comes back.
    let mut game = Match::builder(&ORDERING).role(Role::Client).build();
    let shop = Shop::place(&mut game);
    let yard = Yard::place(&mut game, shop, Rules::of(Style::Alone));
    let builder = yard.builder(&mut game, halves(-6, 0), Team::new(0), 0);
    Production::build_at(&mut game, builder, 0, 0);
    assert_eq!((shop.depots(&mut game), shop.gold(&game)), (vec![], 100));
    assert_eq!(Production::order_of(&game, builder), None);

    // A wall over x −1 to 1 from z 1.25 to 3 holds the centers (±0.5, 1.5) and (±0.5, 2.5): a
    // walker in the box at (0.5, 0.75) goes past it to the nearest cell clear of both, (1.5, 1.5),
    // √1.0625 m off, its center 0.5 m from the wall's edge and √0.5 m from the box's corner.
    let wall = Wall {
        layer: Layer::FIRST,
        surface: None,
        area: Polygon::new(
            [[-4, 5], [4, 5], [4, 12], [-4, 12]]
                .map(|point| point.map(|quarter| Num::QUARTER * quarter))
                .to_vec(),
        )
        .unwrap(),
    };
    let mut game = ordering_match();
    let shop = Shop::place(&mut game);
    let yard = Yard::place(
        &mut game,
        shop,
        Rules {
            walls: vec![wall],
            ..Rules::of(Style::Alone)
        },
    );
    let inside = Vec3::new(Num::HALF, Num::ZERO, Num::QUARTER * 3);
    let pressed = Production::yard_walker(&mut game, inside, Team::new(0), None);
    let builder = yard.builder(&mut game, halves(-6, 0), Team::new(0), 0);
    Production::build_at(&mut game, builder, 0, 0);
    assert_eq!(game.part::<Position>(pressed).get(), halves(3, 3));
}

#[test]
fn two_builders_that_arrive_at_one_place_in_one_tick_place_one_site() {
    // Both in range of the origin, ordered in one tick: the lower stable id's build starts, and
    // the other's placement meets its site, which ends its order with nothing paid.
    let Building {
        mut game,
        shop,
        yard,
    } = Building::new(Rules::of(Style::Alone));
    let first = yard.builder(&mut game, halves(-6, 0), Team::new(0), 0);
    let second = yard.builder(&mut game, halves(6, 0), Team::new(0), 0);
    Production::give_orders(
        &mut game,
        0,
        &[(second, at_point(0, 0)), (first, at_point(0, 0))],
    );
    assert_eq!((shop.depots(&mut game).len(), shop.gold(&game)), (1, 85));
    assert_eq!(
        [
            Production::order_of(&game, first),
            Production::order_of(&game, second)
        ],
        [None, None]
    );
    let spawned = Shop::spawned(&mut game, shop.depot);
    assert_eq!(spawned[0].owner, Some(PlayerSlot::new(0)));
}

#[test]
fn a_limit_counts_the_site_a_build_before_placed_in_its_tick_and_an_option_of_0_holds_none() {
    // Depots of the limit 0. Two builders of player 0, at (-3, 0) and (3, 0), are ordered in one
    // tick to build at (-5, 0) and (5, 0), 15 gold each of 100. Of a count of 1, or an option
    // picked at 1, the lower id's build places its site, and the other's limit counts it and
    // refuses its build; of an option picked at 0, none, both place.
    let option = LimitData::Option(DeclaredName::new("superweapon_limit").unwrap());
    let scene = |limit: &LimitData, picked: u32| {
        let Building {
            mut game,
            shop,
            yard,
        } = Building::new(Rules::of(Style::Alone));
        Production::limit(&mut game, vec![limit.clone()], &[(shop.depot, 0)], picked);
        let first = yard.builder(&mut game, halves(-6, 0), Team::new(0), 0);
        let second = yard.builder(&mut game, halves(6, 0), Team::new(0), 0);
        Production::give_orders(
            &mut game,
            0,
            &[(second, at_point(5, 0)), (first, at_point(-5, 0))],
        );
        let placed = Shop::spawned(&mut game, shop.depot);
        let placed: Vec<_> = placed.iter().map(|spawn| spawn.position.x).collect();
        (placed, shop.gold(&game))
    };
    let one = (vec![Num::int(-5)], 85);
    assert_eq!(scene(&LimitData::Count(NonZeroU32::MIN), 0), one);
    assert_eq!(scene(&option, 1), one);
    assert_eq!(scene(&option, 0), (vec![Num::int(-5), Num::int(5)], 70));
}

#[test]
fn a_predicting_clients_build_reads_only_what_it_holds() {
    // The client predicts player 0's builder and a depot site the server spawned at 10 of its 100
    // life, and holds as the server sent them an enemy walker in the depot's box and a static
    // body beside it. Its builder is ordered to build the depot. The site grows, and its life is
    // the server's to write.
    Release::sync_held(&ORDERING, 12, |game| {
        let shop = Shop::place(game);
        let yard = Yard::place(game, shop, Rules::of(Style::Alone));
        let enemy = Production::yard_walker(game, halves(1, 1), Team::new(1), None);
        game.insert_parts(enemy, Unpredicted);
        let form = BodyForm::new(BodyShape::circle(Num::HALF).unwrap(), Layer::FIRST);
        let post = Navigation::walker_at(game, halves(10, 0))
            .team(Team::new(2))
            .body(form)
            .place(game);
        game.insert_parts(post, Unpredicted);
        let builder = yard.builder(game, halves(-8, 0), Team::new(0), 0);
        Production::build_at(game, builder, 0, 0);
        let site = Site::new(SiteStart {
            action: yard.build,
            rank: Rank::FIRST,
            time: Num::int(4),
            gain: Num::int(90),
            paid: &[],
            holder: None,
        });
        let parts = (
            site,
            SiteProgress::default(),
            StatusTags::from([Production::CONSTRUCTING]),
            Owner::new(PlayerSlot::new(0)),
        );
        let depot = Spawn::of(shop.depot, halves(0, 12))
            .parts(parts)
            .place(game);
        game.part_mut::<Life>(depot).take(Num::int(90));
    });
}
