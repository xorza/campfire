use std::num::NonZeroU16;

use bevy_ecs::query::Without;
use bevy_ecs::system::RunSystemOnce;

use campfire_abilities::*;
use campfire_actions::{
    ActionData, ActionKeys, ActionRange, ActionSlots, ActionTarget, Actions, AttackAim,
    AttackTarget, EffectTo, EndTetheredEffectData, FirstCaseData, FirstEffectData,
    NearestEffectData, ProgressDues, ReplaceEffectData, SlotKind, SpawnBorder, SpawnClearData,
    SpawnEffectData, Targeting, Targets, TetheredEnd, TimedSlots,
};
use campfire_capabilities::Match;
use campfire_capabilities::internals::*;
use campfire_combat::internals::TestWeapon;
use campfire_combat::{
    Combat, DisarmEffectData, KillEffectData, MineSpec, Mines, RespondEffectData, Response,
    Responses, WeaponDamage,
};
use campfire_common::{DeclaredName, PlayerSlot, Ticks};
use campfire_declarations::ById;
use campfire_declarations::internals::BookLoad;
use campfire_math::{Distance, Num, Vec3};
use campfire_names::{Filter, Filters};
use campfire_script::ScriptLimits;
use campfire_sim::Capability;
use campfire_sim::internals::SimWorldInternals;
use campfire_sim::{Position, SimWorld, StableId};
use campfire_stats::{
    ModifierActions, ModifierData, ModifierEffectData, Modifiers, StartActionData, Stats,
};
use campfire_units::internals::Spawn;
use campfire_units::{
    BodyForm, BodyShape, Dead, Deaths, Disguise, Facing, Layer, Orphaned, Owner, StatusTags, Stick,
    Stuck, Tether, Tethered, UnitTypeCore, Units, UnitsWorld,
};
use campfire_values::{
    Allegiance, DamageKind, FilterData, FilterTag, ModifierId, PackageIndex, Rank, Relation,
    TagFilterData, Team, TypeScope, UnitType, VisionShare,
};
use campfire_vision::DisguiseEffectData;

use crate::abilities::{abilities_match, abilities_match_with_modifiers, effect, int};

/// A spawn of a unit of `unit_type`, stuck as `stick` says to the unit it applies to, tethered to
/// the acting unit as `tethered` ends it, and dying 100 ms, 3 ticks, after it spawns under
/// `timed`.
fn spawn(
    unit_type: &str,
    stick: Option<Stick>,
    tethered: Option<Tether>,
    timed: bool,
) -> Box<SpawnEffectData> {
    Box::new(SpawnEffectData {
        count: None,
        scatter: None,
        unit_type: DeclaredName::new(unit_type).unwrap(),
        team: None,
        duration_ms: timed.then(|| int(100)),
        duration_ms_max: None,
        dies: timed,
        stick,
        tethered,
        border: None,
        clear: None,
        inherits: None,
        inside: None,
        open_within: None,
        turned: false,
    })
}

/// A cast at any unit whose resolve spawns a combatant on its target: stuck to it as `stick`
/// says, tethered to the caster as `tethered` ends it, and dying 100 ms, 3 ticks, after it spawns
/// under `timed`.
fn plant(stick: Stick, tethered: Option<Tether>, timed: bool) -> ActionData {
    let spawn = spawn("combatant", Some(stick), tethered, timed);
    ActionData {
        on_resolve: vec![effect(spawn, EffectTo::Reached)],
        ..ActionData::of(
            Targeting::Unit(vec![FilterData::parse("all").unwrap()]),
            CastData::default(),
        )
    }
}

/// A cast of no target whose resolve spawns `spawned` to `to`.
fn spawn_at(spawned: Box<SpawnEffectData>, to: EffectTo) -> ActionData {
    ActionData {
        on_resolve: vec![effect(spawned, to)],
        ..ActionData::of(Targeting::None, CastData::default())
    }
}

/// A cast of no target that ends the combatants tethered to its caster as `end` says.
fn end_tethered(end: TetheredEnd) -> ActionData {
    let kill = EndTetheredEffectData {
        unit_type: DeclaredName::new("combatant").unwrap(),
        end,
    };
    ActionData {
        on_resolve: vec![effect(Box::new(kill), EffectTo::Source)],
        ..ActionData::of(Targeting::None, CastData::default())
    }
}

/// The living units stuck to `host`, by stable id.
fn stuck_to(game: &mut Match, host: StableId) -> Vec<StableId> {
    let mut units = game.query_filtered::<(&StableId, &Stuck), Without<Dead>>();
    let mut stuck: Vec<_> = units
        .iter(game)
        .filter(|(_, stuck)| stuck.host() == host)
        .map(|(&id, _)| id)
        .collect();
    stuck.sort_unstable();
    stuck
}

/// Whether `id` is in the match and dead.
fn dead(game: &Match, id: StableId) -> bool {
    game.entity_of(id)
        .is_some_and(|entity| game.get::<Dead>(entity).is_some())
}

/// The units that died in the last tick.
fn died(game: &Match) -> Vec<StableId> {
    let deaths = game.resource::<Deaths>();
    deaths.iter().map(|death| death.fallen.id).collect()
}

/// The units tethered to `maker`, by stable id.
fn tethered_to(game: &mut Match, maker: StableId) -> Vec<StableId> {
    let mut units = game.query::<(&StableId, &Tethered)>();
    let mut tethered: Vec<_> = units
        .iter(game)
        .filter(|(_, tethered)| tethered.maker() == maker)
        .map(|(&id, _)| id)
        .collect();
    tethered.sort_unstable();
    tethered
}

/// Casts the ability of `caster`'s slot `slot` at `target`, in a tick.
fn cast_slot(game: &mut Match, caster: StableId, slot: u8, target: ActionTarget) {
    ProgressDues::change_unit(game, caster, |progress, dues| {
        progress.order(slot, target, dues);
    });
    game.step();
}

/// Player 0's caster sticks a combatant of 100 ms to an enemy 1 m off: it stands at its host's
/// place as the cast resolves, follows the host to 3 m as the next tick's moves end, and dies in
/// the third tick after its cast, at its life's end, of no killer, in that tick's deaths
/// (04-capabilities/actions.md, A charge is a unit stuck to its target; 04-capabilities/actions.md,
/// A timed charge is a spawn's life). A second, stuck to a host that then dies, leaves with no
/// death as its host's death ends the tick.
#[test]
fn a_stuck_spawn_follows_its_host_dies_at_its_time_and_leaves_with_its_host() {
    let mut game = abilities_match();
    let timed = Abilities::load_weapon(&mut game, "timed", &plant(Stick::Rider, None, true));
    let stay = Abilities::load_weapon(&mut game, "stay", &plant(Stick::Rider, None, false));
    let caster = Abilities::caster(&mut game, timed, 1);
    let host = Spawn::named(&game, "combatant", (1, 0, 0))
        .team(Team::new(1))
        .place(&mut game);
    game.step();
    Abilities::cast(&mut game, caster, ActionTarget::Unit(host));
    let [charge] = stuck_to(&mut game, host)[..] else {
        panic!("one charge on its host");
    };
    let place = |game: &Match, id| game.get::<Position>(game.unit_entity(id)).unwrap().get();
    assert_eq!(place(&game, charge), Vec3::from((1, 0, 0)));
    let entity = game.unit_entity(host);
    *game.get_mut::<Position>(entity).unwrap() = Position::from(Vec3::from((3, 0, 0)));
    game.step();
    assert_eq!(place(&game, charge), Vec3::from((3, 0, 0)));
    assert!(!dead(&game, charge));
    game.step();
    assert!(!dead(&game, charge));
    game.step();
    assert!(dead(&game, charge));
    assert_eq!(died(&game), [charge]);
    assert_eq!(
        game.resource::<Deaths>().iter().next().unwrap().killer,
        None
    );

    let other = Abilities::caster(&mut game, stay, 1);
    Abilities::cast(&mut game, other, ActionTarget::Unit(host));
    let [kept] = stuck_to(&mut game, host)[..] else {
        panic!("one living charge on its host");
    };
    assert_ne!(kept, charge);
    game.drain_life(host);
    game.step();
    assert!(dead(&game, host));
    assert_eq!(game.entity_of(kept), None);
    assert_eq!(died(&game), [host]);
    assert_eq!(Abilities::failed_calls(&mut game), []);
}

/// Player 0's caster plants a tethered combatant on each of two enemies, and a second caster one on
/// the first: the first caster's detonation, of no target, kills its two in the tick it
/// resolves, in that tick's deaths, and spares the second caster's (04-capabilities/actions.md, A
/// remote charge waits for its maker). Then the second caster's death takes its tethered combatant
/// out with no death as the tick ends. A third caster's orphan outlives it, its tie gone, marked
/// and tagged an orphan, and a fourth's removal of its tethered takes them out with no death as
/// the tick ends (04-capabilities/actions.md, A tie names its end).
#[test]
fn a_tie_ends_by_its_detonation_its_removal_or_its_makers_death_and_an_orphan_outlives_it() {
    let mut game = abilities_match();
    let remote = Abilities::load_weapon(
        &mut game,
        "remote",
        &plant(Stick::Rider, Some(Tether::Leaves), false),
    );
    let blow = Abilities::load_weapon(&mut game, "detonate", &end_tethered(TetheredEnd::Dies));
    let tie = |tether| plant(Stick::Rider, Some(tether), false);
    let orphaning = Abilities::load_weapon(&mut game, "orphaning", &tie(Tether::Orphans));
    let clear = Abilities::load_weapon(&mut game, "clear", &end_tethered(TetheredEnd::Leaves));
    let slots = TimedSlots::new(ActionSlots::new([
        (remote, SlotKind::new(0), Rank::new(1)),
        (blow, SlotKind::new(1), Rank::new(1)),
    ]));
    let caster = Spawn::named(&game, "caster", Vec3::ZERO)
        .parts((Owner::new(PlayerSlot::new(0)), slots))
        .place(&mut game);
    let other = Abilities::caster(&mut game, remote, 1);
    let [first, second] = [1, 2].map(|x| {
        Spawn::named(&game, "combatant", (x, 0, 0))
            .team(Team::new(1))
            .place(&mut game)
    });
    game.step();
    Abilities::casts(
        &mut game,
        &[
            (caster, ActionTarget::Unit(first)),
            (other, ActionTarget::Unit(first)),
        ],
    );
    Abilities::cast(&mut game, caster, ActionTarget::Unit(second));
    let mine = tethered_to(&mut game, caster);
    let [kept] = tethered_to(&mut game, other)[..] else {
        panic!("one charge of the other caster");
    };
    assert_eq!(mine.len(), 2);
    assert_eq!(stuck_to(&mut game, first).len(), 2);
    assert!(mine.iter().all(|&charge| !dead(&game, charge)));

    cast_slot(&mut game, caster, 1, ActionTarget::None);
    assert!(mine.iter().all(|&charge| dead(&game, charge)));
    assert_eq!(died(&game), mine);
    assert!(!dead(&game, kept));

    game.drain_life(other);
    game.step();
    assert!(dead(&game, other));
    assert_eq!(game.entity_of(kept), None);
    assert_eq!(died(&game), [other]);

    let parent = Abilities::caster(&mut game, orphaning, 1);
    Abilities::cast(&mut game, parent, ActionTarget::Unit(second));
    let [orphan] = tethered_to(&mut game, parent)[..] else {
        panic!("one tie of the parent");
    };
    let orphaned = |game: &Match| {
        let entity = game.entity_of(orphan).expect("an orphan stays");
        let tags = game.get::<StatusTags>(entity).unwrap().get();
        [
            game.get::<Orphaned>(entity).is_some(),
            tags.contains(Orphaned::TAG.tag()),
            game.get::<Tethered>(entity).is_some(),
        ]
    };
    assert_eq!(orphaned(&game), [false, false, true]);
    game.drain_life(parent);
    game.step();
    assert!(dead(&game, parent));
    assert!(!dead(&game, orphan));
    assert_eq!(orphaned(&game), [true, true, false]);
    game.step();
    assert_eq!(orphaned(&game), [true, true, false]);

    let slots = TimedSlots::new(ActionSlots::new([
        (remote, SlotKind::new(0), Rank::new(1)),
        (clear, SlotKind::new(1), Rank::new(1)),
    ]));
    let sweeper = Spawn::named(&game, "caster", Vec3::ZERO)
        .parts((Owner::new(PlayerSlot::new(0)), slots))
        .place(&mut game);
    game.step();
    Abilities::cast(&mut game, sweeper, ActionTarget::Unit(second));
    let [swept] = tethered_to(&mut game, sweeper)[..] else {
        panic!("one charge of the sweeper");
    };
    cast_slot(&mut game, sweeper, 1, ActionTarget::None);
    assert_eq!(game.entity_of(swept), None);
    assert_eq!(died(&game), []);
    assert!(game.entity_of(orphan).is_some());
    assert_eq!(Abilities::failed_calls(&mut game), []);
}

/// A caster turned 90° spawns a combatant at its place by a turned spawn, which faces 90° as it
/// does, and by one not turned, which faces 0° (04-capabilities/actions.md, A spawn may face as its
/// maker).
#[test]
fn a_turned_spawn_faces_as_its_maker() {
    let mut game = abilities_match();
    let faced = |game: &mut Match, turned| {
        let spawned = SpawnEffectData {
            turned,
            ..*spawn("combatant", None, None, false)
        };
        let name = if turned { "turned" } else { "unturned" };
        let cast =
            Abilities::load_weapon(game, name, &spawn_at(Box::new(spawned), EffectTo::Source));
        let caster = Abilities::caster(game, cast, 1);
        let entity = game.unit_entity(caster);
        game.entity_mut(entity).insert(Facing::of(Num::int(90)));
        game.step();
        Abilities::cast(game, caster, ActionTarget::None);
        let mut units = game.query::<(&UnitType, &Facing)>();
        let combatant = Units::type_named(game, "combatant").unwrap();
        let faces: Vec<Num> = units
            .iter(game)
            .filter(|&(&of, _)| of == combatant)
            .map(|(_, facing)| facing.degrees())
            .collect();
        faces
    };
    assert_eq!(faced(&mut game, true), [Num::int(90)]);
    let mut game = abilities_match();
    assert_eq!(faced(&mut game, false), [Num::ZERO]);
}

/// A maker at 2 m launches a caster tethered to die with it, which spawns at the maker's place.
/// Moved to 5 m, the tied caster casts a spawn to its maker, which stands at the maker's place and
/// sticks to it, where an untied caster's same cast spawns nothing and fails no call
/// (04-capabilities/actions.md, An effect may reach the acting unit's maker). The maker's death
/// leaves the tie alive in its tick, its rider gone with no death, and the tie dies of no killer in
/// the next (04-capabilities/actions.md, A tie may die with its maker).
#[test]
fn a_tie_that_dies_falls_after_its_maker_and_an_effect_reaches_its_maker() {
    let mut game = abilities_match();
    let tie = spawn("caster", None, Some(Tether::Dies), false);
    let launch = Abilities::load_weapon(&mut game, "launch", &spawn_at(tie, EffectTo::Source));
    let mark = spawn("combatant", Some(Stick::Rider), None, false);
    let at_maker = Abilities::load_weapon(&mut game, "at_maker", &spawn_at(mark, EffectTo::Maker));
    let maker = Abilities::caster(&mut game, launch, 1);
    let lone = Abilities::caster(&mut game, at_maker, 1);
    let place = |game: &Match, id| game.get::<Position>(game.unit_entity(id)).unwrap().get();
    let entity = game.unit_entity(maker);
    *game.get_mut::<Position>(entity).unwrap() = Position::from(Vec3::from((2, 0, 0)));
    game.step();
    Abilities::cast(&mut game, maker, ActionTarget::None);
    let [tied] = tethered_to(&mut game, maker)[..] else {
        panic!("one tie of the maker");
    };
    assert_eq!(place(&game, tied), Vec3::from((2, 0, 0)));
    let entity = game.unit_entity(tied);
    let slots = TimedSlots::new(ActionSlots::new([(
        at_maker,
        SlotKind::new(0),
        Rank::new(1),
    )]));
    game.entity_mut(entity).insert(slots);
    *game.get_mut::<Position>(entity).unwrap() = Position::from(Vec3::from((5, 0, 0)));
    game.step();
    Abilities::casts(
        &mut game,
        &[(tied, ActionTarget::None), (lone, ActionTarget::None)],
    );
    let [marked] = stuck_to(&mut game, maker)[..] else {
        panic!("one rider on the maker");
    };
    assert_eq!(place(&game, marked), Vec3::from((2, 0, 0)));
    let mut stuck = game.query::<&Stuck>();
    assert_eq!(stuck.iter(&game).count(), 1);

    game.drain_life(maker);
    game.step();
    assert!(dead(&game, maker));
    assert!(!dead(&game, tied));
    assert_eq!(game.entity_of(marked), None);
    assert_eq!(died(&game), [maker]);
    game.step();
    assert!(dead(&game, tied));
    assert_eq!(died(&game), [tied]);
    assert_eq!(
        game.resource::<Deaths>().iter().next().unwrap().killer,
        None
    );
    assert_eq!(Abilities::failed_calls(&mut game), []);
}

/// Player 0's caster sets a trap on an ally of its team. A cast that trips, of an enemy caster of
/// team 1, at the ally sets the trap off in its place: the trap dies in that tick's deaths, and
/// the cast stuck nothing, as it went back to its order, which resolves in the next tick, the trap
/// gone. A cast of an enemy that does not trip, and one that trips of a caster of the trap's team,
/// resolve and leave the trap be (04-capabilities/actions.md, A booby trap goes off as its building
/// is used). Then a second trap dies in the tick after its host's death, while the riders on the
/// host leave with no death as that death ends its tick.
#[test]
fn a_trap_goes_off_as_an_unfriendly_cast_trips_at_its_host_and_dies_after_its_host() {
    let mut game = abilities_match();
    let trap = Abilities::load_weapon(&mut game, "trap", &plant(Stick::Trap, None, false));
    let ride = Abilities::load_weapon(&mut game, "ride", &plant(Stick::Rider, None, false));
    let tripping = ActionData {
        keys: ActionKeys {
            trips: true,
            ..plant(Stick::Rider, None, false).keys
        },
        ..plant(Stick::Rider, None, false)
    };
    let trip = Abilities::load_weapon(&mut game, "trip", &tripping);
    let caster = |game: &mut Match, action, team| {
        Spawn::named(game, "caster", Vec3::ZERO)
            .team(Team::new(team))
            .parts(Abilities::caster_parts(action, 1))
            .place(game)
    };
    let setter = caster(&mut game, trap, 0);
    let [friend, enemy] = [0, 1].map(|team| caster(&mut game, trip, team));
    let rider = caster(&mut game, ride, 1);
    let host = Spawn::named(&game, "combatant", (1, 0, 0)).place(&mut game);
    game.step();
    Abilities::cast(&mut game, setter, ActionTarget::Unit(host));
    let [set] = stuck_to(&mut game, host)[..] else {
        panic!("one trap on its host");
    };
    Abilities::casts(
        &mut game,
        &[
            (rider, ActionTarget::Unit(host)),
            (friend, ActionTarget::Unit(host)),
        ],
    );
    let riders = stuck_to(&mut game, host);
    assert_eq!(riders.len(), 3);
    assert!(riders.contains(&set));
    assert!(died(&game).is_empty());

    Abilities::cast(&mut game, enemy, ActionTarget::Unit(host));
    assert!(dead(&game, set));
    assert_eq!(died(&game), [set]);
    assert_eq!(stuck_to(&mut game, host).len(), 2);
    game.step();
    assert_eq!(stuck_to(&mut game, host).len(), 3);

    Abilities::cast(&mut game, setter, ActionTarget::Unit(host));
    let traps: Vec<_> = stuck_to(&mut game, host)
        .into_iter()
        .filter(|&id| game.get::<Stuck>(game.unit_entity(id)).unwrap().stick() == Stick::Trap)
        .collect();
    let [second] = traps[..] else {
        panic!("one living trap on its host");
    };
    game.drain_life(host);
    game.step();
    assert!(dead(&game, host));
    assert_eq!(died(&game), [host]);
    assert!(!dead(&game, second));
    assert_eq!(stuck_to(&mut game, host), [second]);
    game.step();
    assert!(dead(&game, second));
    assert_eq!(died(&game), [second]);
    assert_eq!(Abilities::failed_calls(&mut game), []);
}

/// Player 0's caster replaces player 1's combatant at (10, 0, 5), facing 90°, by a bunker, a box
/// of 4 by 2 m: the combatant leaves as the tick ends, with no death, and the bunker stands whole
/// in its place, at its facing, player 1's on its team. A replace of a dead combatant spawns
/// nothing (04-capabilities/actions.md, A replace is an effect).
#[test]
fn a_replace_takes_its_unit_out_with_no_death_and_spawns_its_type_whole_in_its_place() {
    let mut game = abilities_match();
    let bunker = Units::load_type(
        &mut game,
        TypeScope::Mode,
        "bunker",
        &UnitTypeCore::default(),
    );
    let body = BodyShape::box_sized([Num::int(4), Num::int(2)]).unwrap();
    Units::give_type(&mut game, bunker, BodyForm::new(body, Layer::FIRST));
    let replace = ReplaceEffectData {
        unit_type: DeclaredName::new("bunker").unwrap(),
    };
    let data = ActionData {
        on_resolve: vec![effect(Box::new(replace), EffectTo::Reached)],
        ..ActionData::of(
            Targeting::Unit(vec![FilterData::parse("all").unwrap()]),
            CastData::default(),
        )
    };
    let replace = Abilities::load_weapon(&mut game, "replace", &data);
    let caster = Abilities::caster(&mut game, replace, 1);
    let place = |game: &mut Match| {
        Spawn::named(game, "combatant", (10, 0, 5))
            .team(Team::new(1))
            .angle(Num::int(90))
            .parts(Owner::new(PlayerSlot::new(1)))
            .place(game)
    };
    let host = place(&mut game);
    game.step();
    Abilities::cast(&mut game, caster, ActionTarget::Unit(host));
    let bunkers = |game: &mut Match| {
        let mut units = game.query_filtered::<(&StableId, &UnitType), Without<Dead>>();
        let found: Vec<StableId> = units
            .iter(game)
            .filter(|&(_, &of)| of == bunker)
            .map(|(&id, _)| id)
            .collect();
        found
    };
    let [replaced] = bunkers(&mut game)[..] else {
        panic!("one bunker");
    };
    assert_eq!(
        game.part::<Position>(replaced).get(),
        Vec3::from((10, 0, 5))
    );
    assert_eq!(game.part::<Facing>(replaced).degrees(), Num::int(90));
    let side = Allegiance {
        team: Team::new(1),
        owner: Some(PlayerSlot::new(1)),
    };
    assert_eq!(game.allegiance_of(replaced), Some(side));
    assert_eq!(game.part::<UnitType>(replaced), &bunker);
    assert_eq!(game.entity_of(host), None);
    assert_eq!(died(&game), []);
    // A dead combatant is replaced by nothing.
    let host = place(&mut game);
    game.step();
    game.drain_life(host);
    game.step();
    assert!(dead(&game, host));
    Abilities::cast(&mut game, caster, ActionTarget::Unit(host));
    assert_eq!(bunkers(&mut game), [replaced]);
    assert_eq!(Abilities::failed_calls(&mut game), []);
}

/// Player 0's caster lays a border of combatants about an enemy combatant 3 m over (10, 0, 0), of
/// no body, a bound of 0, 2 m apart out to 4 m, clear of enemies within 0.5 m, on the ground under
/// it (04-capabilities/actions.md, A minefield may ring a point). Its first ring of radius 0 + 2 /
/// 2 = 1 holds ⌈2π · 1 / 2⌉ = 4, at 0°, 90°, 180° and 270°, turned counter-clockwise seen from
/// above, but the one at (9, 0, 0), where an enemy stands; the one at (11, 0, 0), where an ally of
/// the caster stands, spawns. Its second of radius 3, within the reach of 4, holds ⌈2π · 3 / 2⌉ =
/// 10; a third, of radius 5, lies past the reach (04-capabilities/actions.md, A minefield is a
/// border of spawns). Centered, it lays one at (10, 0, 0) first, which the host above clears, and
/// rings it as a body of half the spacing: one ring of radius 1 + 1 = 2, of ⌈2π · 2 / 2⌉ = 7, the
/// next, of radius 4, not within the reach.
#[test]
fn a_border_spawns_its_rings_about_its_host_but_where_its_clearance_finds_a_unit() {
    for centered in [false, true] {
        let mut game = abilities_match();
        let spawn = SpawnEffectData {
            count: None,
            scatter: None,
            unit_type: DeclaredName::new("combatant").unwrap(),
            team: None,
            duration_ms: None,
            duration_ms_max: None,
            dies: false,
            stick: None,
            tethered: None,
            border: Some(SpawnBorder {
                spacing: Num::int(2),
                reach: Num::int(4),
                centered,
            }),
            clear: Some(SpawnClearData {
                radius: Num::HALF,
                of: FilterData::parse("enemies").unwrap(),
            }),
            inherits: None,
            inside: None,
            open_within: None,
            turned: false,
        };
        let border = ActionData {
            on_resolve: vec![effect(Box::new(spawn), EffectTo::Reached)],
            ..ActionData::of(
                Targeting::Unit(vec![FilterData::parse("all").unwrap()]),
                CastData::default(),
            )
        };
        let border = Abilities::load_weapon(&mut game, "border", &border);
        let caster = Abilities::caster(&mut game, border, 1);
        let place = |game: &mut Match, at: (i32, i32, i32), team| {
            Spawn::named(game, "combatant", at)
                .team(Team::new(team))
                .place(game)
        };
        let host = place(&mut game, (10, 3, 0), 1);
        let enemy = place(&mut game, (9, 0, 0), 1);
        let ally = place(&mut game, (11, 0, 0), 0);
        game.step();
        Abilities::cast(&mut game, caster, ActionTarget::Unit(host));
        let mut units = game.query::<(&StableId, &Position)>();
        let mut spawned: Vec<(StableId, Vec3)> = units
            .iter(&game)
            .filter(|(id, _)| ![caster, host, enemy, ally].contains(id))
            .map(|(&id, position)| (id, position.get()))
            .collect();
        spawned.sort_unstable_by_key(|&(id, _)| id);
        let center = Vec3::from((10, 0, 0));
        // Each point past the first ring stands where its angle's sine and cosine, each rounded
        // once, put it: within a few of a `Num`'s steps of its ring, on the ground.
        let on_ring = |points: &[(StableId, Vec3)], radius: i64| {
            for &(_, at) in points {
                let off = (at.distance(center) - Num::int(radius)).abs();
                assert!(off <= Num::from_bits(4), "{at:?} lies {off:?} off its ring");
                assert_eq!(at.y, Num::ZERO, "{at:?}");
            }
        };
        if centered {
            assert_eq!(spawned.len(), 7);
            assert_eq!(spawned[0].1, Vec3::from((12, 0, 0)));
            on_ring(&spawned, 2);
        } else {
            let first: Vec<Vec3> = spawned[..3].iter().map(|&(_, at)| at).collect();
            let expected = [(11, 0, 0), (10, 0, -1), (10, 0, 1)].map(Vec3::from);
            assert_eq!(first, expected);
            assert_eq!(spawned.len(), 13);
            on_ring(&spawned[3..], 3);
            assert_eq!(spawned[3].1, Vec3::from((13, 0, 0)));
        }
        assert_eq!(Abilities::failed_calls(&mut game), []);
    }
}

/// A disarm at a mine of a least life of 1 takes the 4 mines it held and its life down to that
/// least, with no detonation and no death; one at a unit of no mine, and one at a mine of no
/// least, take each out as the tick ends, with no death (04-capabilities/combat.md, A disarm is an
/// effect).
#[test]
fn a_disarm_empties_a_mine_down_to_its_least_and_takes_any_other_unit_out_with_no_death() {
    for least in [Some(Num::ONE), None] {
        let mut game = abilities_match();
        let disarm = ActionData {
            on_resolve: vec![effect(Box::new(DisarmEffectData {}), EffectTo::Reached)],
            ..ActionData::of(
                Targeting::Unit(vec![FilterData::parse("all").unwrap()]),
                CastData::default(),
            )
        };
        let disarm = Abilities::load_weapon(&mut game, "disarm", &disarm);
        let blast = TestWeapon {
            damage: WeaponDamage::amount([Num::int(10)]),
            ..TestWeapon::new(
                Filter::of_match(&game, "enemies"),
                ActionRange::meters(Num::ZERO),
                Ticks::ZERO,
            )
        };
        let blast = Combat::add_weapon(&mut game, blast);
        let spec = MineSpec {
            action: blast,
            touchers: Filters::from(Filter::of_match(&game, "neutrals")),
            count: NonZeroU16::new(4).unwrap(),
            moved: Distance::ZERO,
            spend: DamageKind::new(0),
            least,
            drain: None,
        };
        let combatant = Units::type_named(&game, "combatant").unwrap();
        Units::give_type(&mut game, combatant, spec);
        let place = |game: &mut Match, name, x| {
            Spawn::named(game, name, (x, 0, 0))
                .team(Team::new(1))
                .place(game)
        };
        let mine = place(&mut game, "combatant", 5);
        let plain = place(&mut game, "caster", 7);
        let caster = Abilities::caster(&mut game, disarm, 1);
        game.step();
        let whole = Stats::health(&game, mine);
        assert!(whole > 1);
        assert_eq!(game.part::<Mines>(mine).left(), 4);
        Abilities::cast(&mut game, caster, ActionTarget::Unit(mine));
        game.step();
        if least.is_some() {
            assert_eq!(Stats::health(&game, mine), 1);
            assert_eq!(game.part::<Mines>(mine).left(), 0);
            assert!(!dead(&game, mine));
        }
        Abilities::cast(&mut game, caster, ActionTarget::Unit(plain));
        game.step();
        game.step();
        assert!(game.entity_of(plain).is_none());
        assert_eq!(game.entity_of(mine).is_some(), least.is_some());
        assert_eq!(died(&game), []);
    }
}

/// A `nearest` of a reach of 5 m at the unit a cast reached gives its list the nearest enemy of
/// the caster but that unit, and a `respond` of `magic` there sets off its response to that kind,
/// from the caster, its limit left whole: of the reached unit at 5 m, an ally at 6, an enemy at 8
/// and one at 9, the one at 8 takes `aflame`. One that holds `burned`, which spends its response,
/// takes nothing, as a `nearest` passes over no unit its filter selects
/// (04-capabilities/actions.md, An effect may reach the nearest unit; 04-capabilities/combat.md,
/// A response may be set off).
#[test]
fn a_respond_at_the_nearest_enemy_sets_off_its_response_unless_spent() {
    for spent in [false, true] {
        let modifiers = [
            ("aflame", ModifierData::default()),
            ("burned", ModifierData::default()),
        ];
        let mut game = abilities_match_with_modifiers("", &modifiers);
        let [aflame, burned] = ["aflame", "burned"]
            .map(|name| Stats::modifier(&game, PackageIndex::MODE, name).unwrap());
        let response = Response {
            kinds: Box::new([DamageKind::new(1)]),
            limit: Num::int(20),
            window: Ticks::new(60),
            modifiers: Box::new([aflame]),
            spent_by: Box::new([burned]),
        };
        let combatant = Units::type_named(&game, "combatant").unwrap();
        Units::give_type(&mut game, combatant, Responses::from([response]));
        let respond = RespondEffectData {
            kind: DeclaredName::new("magic").unwrap(),
        };
        let nearest = NearestEffectData {
            reach: Num::int(5),
            affects: FilterData::parse("enemies").unwrap(),
            then: vec![effect(Box::new(respond), EffectTo::Reached)],
        };
        let spread = ActionData {
            on_resolve: vec![effect(Box::new(nearest), EffectTo::Reached)],
            ..ActionData::of(
                Targeting::Unit(vec![FilterData::parse("all").unwrap()]),
                CastData::default(),
            )
        };
        let spread = Abilities::load_weapon(&mut game, "spread", &spread);
        let place = |game: &mut Match, x, team| {
            Spawn::named(game, "combatant", (x, 0, 0))
                .team(Team::new(team))
                .place(game)
        };
        let units = [(5, 1), (6, 0), (8, 1), (9, 1)].map(|(x, team)| place(&mut game, x, team));
        let [reached, _, nearest, _] = units;
        if spent {
            Stats::apply(&mut game, nearest, burned, None);
        }
        let caster = Abilities::caster(&mut game, spread, 1);
        Abilities::cast(&mut game, caster, ActionTarget::Unit(reached));
        game.step();
        let lit = units.map(|unit| {
            let modifiers = game.try_part::<Modifiers>(unit);
            modifiers.is_some_and(|modifiers| modifiers.get(aflame, Some(caster)).is_some())
        });
        assert_eq!(lit, [false, false, !spent, false]);
        assert_eq!(Abilities::failed_calls(&mut game), []);
    }
}

/// A burning that spreads, as the Zero Hour import composes it: `aflame`, of 400 ms, 12 ticks,
/// starts a timer of 100 ms, 3 ticks, whose run-out, while its unit is aflame, sets off the
/// `magic` response of the nearest unit neither aflame nor the one it applies to within 3 m and
/// starts the timer again; the response applies `aflame` (09-zero-hour.md, A fire spreads by a
/// timer).
#[test]
fn a_burning_lights_the_nearest_unit_each_time_its_timer_runs_out_while_it_burns() {
    let tagged = |tag| vec![DeclaredName::new(tag).unwrap()];
    let modifiers = [
        (
            "aflame",
            ModifierData {
                duration_ms: Some(int(400)),
                start_action: DeclaredName::new("spread_start"),
                tags: tagged("aflame"),
                ..ModifierData::default()
            },
        ),
        (
            "timer",
            ModifierData {
                expire_action: DeclaredName::new("spread_try"),
                ..ModifierData::default()
            },
        ),
    ];
    let mut game = abilities_match_with_modifiers("", &modifiers);
    let [aflame, timer] =
        ["aflame", "timer"].map(|name| Stats::modifier(&game, PackageIndex::MODE, name).unwrap());
    let response = Response {
        kinds: Box::new([DamageKind::new(1)]),
        limit: Num::int(20),
        window: Ticks::new(60),
        modifiers: Box::new([aflame]),
        spent_by: Box::new([]),
    };
    let combatant = Units::type_named(&game, "combatant").unwrap();
    Units::give_type(&mut game, combatant, Responses::from([response]));
    let start_timer = || {
        let timer = ModifierEffectData {
            id: DeclaredName::new("timer").unwrap(),
            duration_ms: Some(int(100)),
            duration_ms_max: None,
        };
        effect(Box::new(timer), EffectTo::Reached)
    };
    let respond = RespondEffectData {
        kind: DeclaredName::new("magic").unwrap(),
    };
    let nearest = NearestEffectData {
        reach: Num::int(3),
        affects: FilterData::parse("all:!aflame").unwrap(),
        then: vec![effect(Box::new(respond), EffectTo::Reached)],
    };
    let when = TagFilterData::new([FilterTag {
        name: DeclaredName::new("aflame").unwrap(),
        negated: false,
    }]);
    let try_spread = FirstEffectData(vec![FirstCaseData {
        when: Some(when),
        chance: None,
        then: vec![effect(Box::new(nearest), EffectTo::Reached), start_timer()],
    }]);
    let load = |game: &mut Match, name, list| {
        let data = ActionData {
            section: Box::new(StartActionData::default()),
            on_resolve: list,
            ..ActionData::of(
                Targeting::Unit(vec![FilterData::parse("all").unwrap()]),
                CastData::default(),
            )
        };
        let action = Actions::load(game, PackageIndex::MODE, name, &data, None, 1).unwrap();
        Actions::load_effect_lists(game, action, PackageIndex::MODE, &data);
        action
    };
    let start = load(&mut game, "spread_start", vec![start_timer()]);
    let try_spread = load(
        &mut game,
        "spread_try",
        vec![effect(Box::new(try_spread), EffectTo::Reached)],
    );
    ById::<ModifierId, ModifierActions>::amend(&mut game, |_, book| {
        let actions = |start, expire| ModifierActions {
            interval: None,
            start,
            expire,
        };
        book.set(aflame, actions(Some(start), None));
        book.set(timer, actions(None, Some(try_spread)));
    });
    // A row of units 2 m apart from 10 m, and one at 30 m, out of every reach. Each hop takes 4
    // ticks: the start's cast in the tick after the burning's, and the timer's 3. The first
    // unit, lit in tick 0, lights the second in tick 4, which lights the third in tick 8, past
    // the first's reach; the one at 30 m is never lit. The first's 12 ticks of burning end as
    // tick 13 starts, and its timer, due in tick 16, finds it out and stops; the second's try in
    // tick 16 lights it again, as nothing burns it out. A burning whose source leaves the match
    // as it lights the first spreads alike, each cast through its carrier for the source's side
    // (04-capabilities/stats.md, A gone source's side acts through the carrier).
    for (row, gone) in [(0, false), (100, true)] {
        let units = [10, 12, 14, 30].map(|x| {
            Spawn::named(&game, "combatant", (x, 0, row))
                .team(Team::new(1))
                .place(&mut game)
        });
        let caster = Spawn::named(&game, "caster", (0, 0, row)).place(&mut game);
        Stats::apply(&mut game, units[0], aflame, Some(caster));
        if gone {
            let entity = game.unit_entity(caster);
            game.despawn(entity);
        }
        let mut burning = Vec::new();
        for _ in 0..18 {
            game.step();
            burning.push(units.map(|unit| {
                let modifiers = game.try_part::<Modifiers>(unit);
                modifiers.is_some_and(|modifiers| {
                    (modifiers.iter()).any(|carried| carried.instance.id == aflame)
                })
            }));
        }
        let first_lit = |at: usize| burning.iter().position(|burning| burning[at]);
        assert_eq!(
            [0, 1, 2, 3].map(first_lit),
            [Some(0), Some(4), Some(8), None],
            "{gone}"
        );
        let first: Vec<bool> = burning.iter().map(|burning| burning[0]).collect();
        assert_eq!(
            first[12..],
            [true, false, false, false, true, true],
            "{gone}"
        );
        assert_eq!(Abilities::failed_calls(&mut game), []);
    }
}

/// A kill cast at an enemy combatant takes its life whole: it dies in the tick of the cast, of no
/// killer, as `ctx.kill` kills (04-capabilities/combat.md, A kill is an effect).
#[test]
fn a_kill_takes_its_units_life_whole_and_it_dies_of_no_killer() {
    let mut game = abilities_match();
    let kill = ActionData {
        on_resolve: vec![effect(Box::new(KillEffectData {}), EffectTo::Reached)],
        ..ActionData::of(
            Targeting::Unit(vec![FilterData::parse("all").unwrap()]),
            CastData::default(),
        )
    };
    let kill = Abilities::load_weapon(&mut game, "kill", &kill);
    let caster = Abilities::caster(&mut game, kill, 1);
    let victim = Spawn::named(&game, "combatant", (1, 0, 0))
        .team(Team::new(1))
        .place(&mut game);
    game.step();
    assert!(Stats::health(&game, victim) > 0);
    Abilities::cast(&mut game, caster, ActionTarget::Unit(victim));
    assert_eq!(Stats::health(&game, victim), 0);
    assert!(dead(&game, victim));
    assert_eq!(died(&game), [victim]);
    assert_eq!(
        game.resource::<Deaths>().iter().next().unwrap().killer,
        None
    );
    assert_eq!(Abilities::failed_calls(&mut game), []);
}

/// A disguise cast at an enemy of team 1 gives its caster that enemy's type and team: team 1 and
/// a team friendly to it take the caster as an enemy no more, a team hostile to both still does,
/// and a unit disguised as the caster takes its disguise; the caster's attack target 5 m away
/// leaves it, beyond its reveal range of 2 m, and one 2 m away ends it
/// (04-capabilities/vision.md, A disguise is a look and a pass).
#[test]
fn a_disguise_takes_its_targets_look_passes_its_team_and_ends_near_its_attack_target() {
    let declared = [
        Capability::Stats,
        Capability::Combat,
        Capability::Abilities,
        Capability::Vision,
    ];
    let mut game = Abilities::match_of(ScriptLimits::ROOMY, &declared);
    let range = Distance::new(Num::int(2)).unwrap();
    let data = DisguiseEffectData {
        reveal_range: Some(range),
    };
    let disguise = ActionData {
        on_resolve: vec![effect(Box::new(data), EffectTo::Reached)],
        ..ActionData::of(
            Targeting::Unit(vec![FilterData::parse("all").unwrap()]),
            CastData::default(),
        )
    };
    let disguise = Abilities::load_weapon(&mut game, "disguise", &disguise);
    let enemy = |game: &mut Match, x| {
        Spawn::named(game, "combatant", (x, 0, 0))
            .team(Team::new(1))
            .place(game)
    };
    let (far, near) = (enemy(&mut game, 5), enemy(&mut game, 2));
    let caster = Abilities::caster(&mut game, disguise, 1);
    let mut relations = game.relations_mut();
    relations.set(
        Team::new(3),
        Team::new(1),
        Relation::Friendly,
        VisionShare::Shared,
    );
    let enemy_of = |game: &mut Match, team: u8| {
        game.run_system_once(move |targets: Targets<'_, '_>| {
            targets.enemy(Team::new(team), caster).is_some()
        })
        .unwrap()
    };
    game.step();
    assert_eq!([1, 2, 3].map(|team| enemy_of(&mut game, team)), [true; 3]);
    Abilities::cast(&mut game, caster, ActionTarget::Unit(far));
    game.step();
    let combatant = Units::type_named(&game, "combatant").unwrap();
    let disguised = Disguise {
        unit_type: combatant,
        team: Team::new(1),
        player_slot: None,
        reveal_range: Some(range),
    };
    assert_eq!(*game.part::<Disguise>(caster), disguised);
    assert_eq!(
        [0, 1, 2, 3].map(|team| enemy_of(&mut game, team)),
        [false, false, true, false]
    );
    let copier = Spawn::named(&game, "caster", (0, 0, 3))
        .parts(Abilities::caster_parts(disguise, 1))
        .place(&mut game);
    Abilities::cast(&mut game, copier, ActionTarget::Unit(caster));
    game.step();
    assert_eq!(*game.part::<Disguise>(copier), disguised);
    let aim = |game: &mut Match, target| {
        ProgressDues::change_unit(game, caster, |progress, dues| {
            let target = AttackTarget::ordered(AttackAim::Enemy(target));
            progress.set_attack_target(Some(target), dues);
        });
        game.step();
        game.try_part::<Disguise>(caster).is_some()
    };
    assert!(aim(&mut game, far));
    assert!(!aim(&mut game, near));
    assert_eq!([1, 2].map(|team| enemy_of(&mut game, team)), [true; 2]);
    assert_eq!(Abilities::failed_calls(&mut game), []);
}
