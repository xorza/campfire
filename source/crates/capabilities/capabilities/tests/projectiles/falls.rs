use bevy_ecs::entity::Entity;
use campfire_abilities::{Abilities, CastData};
use campfire_actions::{
    ActionData, ActionKeys, ActionRange, ActionTarget, Actions, EffectTo, LaunchLists,
    ListedEffect, RangeField, SpawnBorder, SpawnClearData, SpawnEffectData, Targeting,
};
use campfire_areas::{AreaData, AreaInsideData, Areas, LandEffectData};
use campfire_capabilities::Match;
use campfire_capabilities::internals::{AbilitiesFixtures, ActionsFixtures};
use campfire_combat::internals::Armed;
use campfire_combat::{DeathActionData, DeathActions, KillEffectData};
use campfire_common::DeclaredName;
use campfire_math::{Distance, Num, Vec3};
use campfire_projectiles::*;
use campfire_script::ScriptLimits;
use campfire_sim::internals::SimWorldInternals;
use campfire_sim::{Capability, Position, SimComponent, SimWorld, StableId};
use campfire_stats::Stats;
use campfire_units::internals::Spawn;
use campfire_units::{BodyForm, BodyShape, Deaths, Layer, UnitTypeCore, Units};
use campfire_values::{FilterData, PackageIndex, Ranked, RelationSet, Team, TypeScope, UnitType};

use crate::abilities::effect;
use crate::projectiles::{deck_over, target, volley_match, volley_match_of};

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
    let (mut game, enemy) = drop(at_one.clone(), ProjectileHits::Nothing, (10, 0, 0));
    let mut want = some(&fallen[..4]);
    want.push(None);
    assert_eq!(heights(&mut game, 5), want);
    assert_eq!(Stats::health(&game, enemy), 100);
    // Over an ally 2 m tall about (1, 0, 0), one that ends over its allies ends as it meets the
    // ally's volume at 1.9375 m in its fourth tick, striking nothing, as Zero Hour's bomb dies over
    // the structures under it; one that ends over its enemies alone passes the ally and ends below
    // 1 m in its fifth (04-capabilities/actions.md, A fall may end over the structures under it).
    for (relations, ends) in [(RelationSet::Allies, 3), (RelationSet::Enemies, 4)] {
        let over = FilterData {
            relations,
            tags: Vec::new(),
        };
        let (mut game, enemy) = drop(
            at_one.clone().over(over),
            ProjectileHits::Nothing,
            (10, 0, 0),
        );
        let tall = *game.part::<UnitType>(enemy);
        let ally = Spawn::of(tall, (1, 0, 0)).place(&mut game);
        let mut want = some(&fallen[..ends]);
        want.push(None);
        assert_eq!(heights(&mut game, ends + 1), want);
        assert_eq!(Stats::health(&game, ally), 100);
    }
    // With no drag, by its ½ m a tick squared alone, it falls ½, 1½ and 3 m in its first 3
    // ticks, `v ← v + ½` summed, and 5 m in its fourth, to the ground.
    let free = at_one.clone().drag(FallDrag::None);
    let (mut game, _) = drop(free, ProjectileHits::Nothing, (10, 0, 0));
    let free_fallen = ["4.5", "3.5", "2"].map(|text| text.parse().unwrap());
    let mut want = some(&free_fallen);
    want.push(None);
    assert_eq!(heights(&mut game, 4), want);
    // A restored fall's state holds on a falling projectile, of any count of ticks, whose drop
    // past what its flight reaches ends it, and the state of another flight does not.
    let (mut game, _) = drop(at_one.clone(), ProjectileHits::Nothing, (10, 0, 0));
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
    let (mut game, bomb) = bombs(at_one.clone(), ProjectileHits::Nothing);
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
    let (mut game, bomb) = bombs(at_one.clone(), ProjectileHits::Nothing);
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

#[test]
fn a_bomb_that_falls_through_a_deck_ends_on_it() {
    // Falling from 5 m to 4.5, 3.75, 2.875, 1.9375 and 0.96875 m, it ends in its fourth tick on a
    // deck at 2 m, and in its fifth on one at 1.9375 m, which its fourth only reaches. One that
    // ends below 1 m ends in its third tick over the deck at 2 m, 0.875 m over it.
    for (height, end_height, stood) in [("2", 0, 3), ("1.9375", 0, 4), ("2", 1, 2)] {
        let fall = FreeFallData::new(Num::int(450), Num::int(end_height)).unwrap();
        let (mut game, _) = drop(fall, ProjectileHits::Nothing, (10, 0, 0));
        deck_over(&mut game, height.parse().unwrap());
        let fell: Vec<bool> = heights(&mut game, 5).iter().map(Option::is_some).collect();
        let want: Vec<bool> = (0..5).map(|tick| tick < stood).collect();
        assert_eq!(fell, want, "a deck at {height} m");
    }
}

#[test]
fn a_cast_drops_its_falling_delivery_from_where_its_caster_stands() {
    // A caster 5 m up at (0, 5, 0), as a flier hovers, casts anywhere at a point 2 m off a bomb of
    // no drag, by 450 m/s², ½ m a tick squared: its bomb launches at rest where the caster
    // stands, not at the point, and falls straight down by ½, 1½ and 3 m in its first 3 ticks,
    // as Zero Hour's Helix drops its napalm bomb from where it hovers (09-zero-hour.md, A flier may
    // drop a bomb).
    let mut game = Abilities::match_of(
        ScriptLimits::ROOMY,
        &[
            Capability::Stats,
            Capability::Combat,
            Capability::Abilities,
            Capability::Projectiles,
        ],
    );
    Abilities::load_stats(&mut game);
    let bomb = Units::load_type(&mut game, TypeScope::Mode, "bomb", &UnitTypeCore::default());
    let fall = FreeFallData::new(Num::int(450), Num::ONE).unwrap();
    let flight = ProjectileFlightData::Fall(fall.drag(FallDrag::None));
    let data = ProjectileData::flying_as(Num::int(30), flight);
    Projectiles::load_type(&mut game, bomb, &data.hitting(ProjectileHits::Nothing));
    let drop = ActionData {
        delivery: Some(Box::new(ProjectileDeliveryData::one(
            DeclaredName::new("bomb").unwrap(),
        ))),
        ..ActionData::of(Targeting::Point, CastData::default())
    };
    let drop = ActionData {
        keys: ActionKeys {
            range: Some(Ranked::One(RangeField::Range(ActionRange::Global))),
            ..drop.keys
        },
        ..drop
    };
    let action = Actions::load(&mut game, PackageIndex::MODE, "drop", &drop, None, 1).unwrap();
    let caster = Abilities::caster(&mut game, action, 1);
    *game.part_mut::<Position>(caster) = Position::from(Vec3::from((0, 5, 0)));
    Abilities::cast(
        &mut game,
        caster,
        ActionTarget::Point(Vec3::from((2, 0, 0))),
    );
    let mut fallen = vec![Projectiles::projectiles(&game)];
    for _ in 0..3 {
        game.step();
        fallen.push(Projectiles::projectiles(&game));
    }
    let at = |y: &str| vec![Vec3::new(Num::ZERO, y.parse().unwrap(), Num::ZERO)];
    assert_eq!(fallen, [at("5"), at("4.5"), at("3.5"), at("2")]);
}

/// A bomb of life whose death action lays a centered border of mines, 2 m apart out to 3 m, clear
/// of projectiles within ½ m, where it dies over the origin, lays it on the ground under it, as the
/// cluster mines' bomb lays its mines (04-capabilities/actions.md, A minefield may ring a point):
/// one at the origin, which the dead bomb above does not clear, as a clearance finds the living
/// alone, then one ring of radius 1 + 1 = 2 about it, of ⌈2π · 2 / 2⌉ = 7, the first at (2, 0, 0),
/// as the tick it dies ends.
#[test]
fn a_bomb_whose_death_lays_a_border_lays_it_on_the_ground_under_it() {
    let at_one = FreeFallData::new(Num::int(450), Num::ONE).unwrap();
    let (mut game, bomb) = bombs(at_one, ProjectileHits::Nothing);
    Armed::unarmed(Num::int(10)).give(&mut game, bomb);
    let mine = Units::load_type(&mut game, TypeScope::Mode, "mine", &UnitTypeCore::default());
    let field = SpawnEffectData {
        count: None,
        scatter: None,
        unit_type: DeclaredName::new("mine").unwrap(),
        team: None,
        duration_ms: None,
        duration_ms_max: None,
        dies: false,
        stick: None,
        tethered: None,
        border: Some(SpawnBorder {
            spacing: Num::int(2),
            reach: Num::int(3),
            centered: true,
        }),
        clear: Some(SpawnClearData {
            radius: Num::HALF,
            of: FilterData::parse("all:projectile").unwrap(),
        }),
        inherits: None,
        inside: None,
        open_within: None,
        turned: false,
    };
    let lay = ActionData {
        on_resolve: vec![effect(Box::new(field), EffectTo::Source)],
        ..ActionData::of(Targeting::None, DeathActionData::default())
    };
    let lay = Abilities::load_weapon(&mut game, "lay", &lay);
    DeathActions::give(&mut game, bomb, &[lay]);
    fire(&mut game, bomb, (10, 0, 0));
    let mines = |game: &mut Match| {
        let mut units = game.query::<(&StableId, &UnitType, &Position)>();
        let mut mines: Vec<(StableId, Vec3)> = (units.iter(game))
            .filter(|&(_, &unit_type, _)| unit_type == mine)
            .map(|(&id, _, position)| (id, position.get()))
            .collect();
        mines.sort_unstable_by_key(|&(id, _)| id);
        mines.into_iter().map(|(_, at)| at).collect::<Vec<_>>()
    };
    game.steps(5);
    assert_eq!(mines(&mut game), []);
    game.step();
    let laid = mines(&mut game);
    assert_eq!(laid.len(), 8);
    assert_eq!(laid[..2], [Vec3::ZERO, Vec3::from((2, 0, 0))]);
    assert!(laid.iter().all(|at| at.y == Num::ZERO), "{laid:?}");
}

/// A bomb whose death action lands an area of radius 2 and a delay of 300 ms, which kills each
/// enemy it reaches, lands it where the bomb dies, over the origin, and reaches the enemy whose
/// body of 1 m stands 2 m off once the delay passes, the bomb dead by then, as the EMP Pulse's
/// bomb lands its spheroid (09-zero-hour.md, A leaflet's and a pulse's ends disable): the bomb
/// dies in the sixth step, as the border's above, its area lands as the next tick's landings
/// run, which come before its deaths, and triggers ⌈0.3 · 30⌉ = 9 ticks after, so the enemy's
/// 100 is whole 9 steps after the death and gone the step after.
#[test]
fn a_bomb_whose_death_lands_an_area_reaches_the_enemy_under_it_after_its_delay() {
    let mut game = volley_match_of(&[
        Capability::Stats,
        Capability::Combat,
        Capability::Projectiles,
        Capability::Areas,
    ]);
    let bomb = Units::load_type(&mut game, TypeScope::Mode, "bomb", &UnitTypeCore::default());
    let at_one = FreeFallData::new(Num::int(450), Num::ONE).unwrap();
    let data = ProjectileData::flying_as(Num::int(30), ProjectileFlightData::Fall(at_one));
    Projectiles::load_type(&mut game, bomb, &data.hitting(ProjectileHits::Nothing));
    Armed::unarmed(Num::int(10)).give(&mut game, bomb);
    let pulse = UnitTypeCore::default();
    let pulse = Units::load_type(&mut game, TypeScope::Mode, "pulse", &pulse);
    let area = AreaData {
        radius: Distance::new(Num::int(2)).unwrap(),
        delay_ms: 300,
        duration_ms: 0,
        affects: None,
        inside: AreaInsideData::default(),
    };
    Areas::load_type(&mut game, pulse, PackageIndex::MODE, &area);
    let kill: Box<dyn ListedEffect> = Box::new(KillEffectData {});
    let land: Box<dyn ListedEffect> = Box::new(LandEffectData {
        area: DeclaredName::new("pulse").unwrap(),
        lists: LaunchLists {
            on_hit: vec![effect(kill, EffectTo::Reached)],
            on_end: Vec::new(),
        },
    });
    let lands = ActionData {
        on_resolve: vec![effect(land, EffectTo::Source)],
        ..ActionData::of(Targeting::None, DeathActionData::default())
    };
    let lands = Abilities::load_weapon(&mut game, "lands", &lands);
    DeathActions::give(&mut game, bomb, &[lands]);
    let enemy = fire(&mut game, bomb, (2, 0, 0));
    game.steps(5);
    assert_eq!(game.resource::<Deaths>().iter().count(), 0);
    game.step();
    assert_eq!(game.resource::<Deaths>().iter().count(), 1);
    game.steps(9);
    assert_eq!(Stats::health(&game, enemy), 100);
    game.step();
    assert_eq!(Stats::health(&game, enemy), 0);
}
