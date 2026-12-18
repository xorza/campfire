use std::collections::BTreeMap;
use std::num::NonZeroU16;

use campfire_abilities::internals::scaling_stats;
use campfire_abilities::*;
use campfire_actions::{
    ActionData, ActionKeys, ActionRange, ActionSlots, ActionTarget, AttackAim, AttackTarget,
    EffectData, EffectTo, LaunchLists, ListedEffect, ProgressDues, RangeField, SlotKind,
    SpawnEffectData, SpawnScatter, Targeting, TimedSlots,
};
use campfire_areas::{Area, AreaData, AreaInsideData, Areas, LandEffectData};
use campfire_capabilities::internals::*;
use campfire_capabilities::{Match, Release};
use campfire_combat::{
    AttackData, Damage, DamageCause, DamageEffectData, DamagePass, PassEntry, Pulse, PulseAim,
    Pulses, SplashData,
};
use campfire_common::{DeclaredName, Tick, Ticks};
use campfire_geometry::Polygon;
use campfire_math::{Distance, Num, Vec3};
use campfire_navigation::{Navigation, Walker};
use campfire_projectiles::{ProjectileData, ProjectileFlightData, Projectiles, StraightData};
use campfire_script::internals::FailedCall;
use campfire_script::{ApiError, FailureKind, ScriptLimits};
use campfire_sim::internals::SimWorldInternals;
use campfire_sim::{Capability, Position, SimWorld, StableId};
use campfire_stats::{ModifierData, StatBook, StatRule, StatValue, Stats, StatsData};
use campfire_units::internals::Spawn;
use campfire_units::{Body, Layer, Life, Surfaces, UnitTypeCore, Units, UnitsWorld, Wall};
use campfire_values::{
    Block, DamageKind, FilterData, Number, PackageIndex, Rank, Ranked, Speed, Stat, Team,
    TypeScope, UnitType,
};

use crate::abilities::{effect, int, sapper, scaling, stat_attack};
use crate::param;

/// A match of stats, combat, abilities, projectiles and areas whose `fighter` type has 40 attack
/// damage and 1 armor, which its weapons read as their damage and their rate, with a homing
/// `bolt` of 30 m a second; `mark`, a shield of the `sap` param of the action that applies it;
/// `ward`, a shield of 100; and `blast` and `ring`, areas of 2 m on enemies, of no delay and no
/// duration.
fn weapon_match() -> (Match, UnitType) {
    let declared = [
        Capability::Stats,
        Capability::Combat,
        Capability::Abilities,
        Capability::Projectiles,
        Capability::Areas,
    ];
    let mut game = Abilities::match_of(ScriptLimits::ROOMY, &declared);
    let fighter = Units::load_type(
        &mut game,
        TypeScope::Mode,
        "fighter",
        &UnitTypeCore::default(),
    );
    Abilities::give_caster(&mut game, fighter, 100, 20);
    let flat = |value| StatValue {
        base: Num::int(value),
        per_level: Num::ZERO,
    };
    let [attack_damage, armor] = ["attack_damage", "armor"].map(|name| Stat::named(name).unwrap());
    let growth = StatsData::from([(attack_damage, flat(40)), (armor, flat(1))]);
    let rules: BTreeMap<_, _> = scaling_stats()
        .map(|stat| (stat, StatRule::default()))
        .into();
    let mut book = StatBook::new(&rules, Num::int(6));
    book.add_type(fighter, &growth).unwrap();
    Stats::load_book(&mut game, book);
    let bolt = Units::load_type(&mut game, TypeScope::Mode, "bolt", &UnitTypeCore::default());
    let homing = ProjectileFlightData::Homing(StraightData::default());
    let flight = ProjectileData::flying_as(Num::int(30), homing);
    Projectiles::load_type(&mut game, bolt, &flight);
    for name in ["blast", "ring"] {
        let area = Units::load_type(&mut game, TypeScope::Mode, name, &UnitTypeCore::default());
        let data = AreaData {
            radius: Distance::new(Num::int(2)).unwrap(),
            delay_ms: 0,
            duration_ms: 0,
            affects: None,
            inside: AreaInsideData::default(),
        };
        Areas::load_type(&mut game, area, PackageIndex::MODE, &data);
    }
    for (name, shield) in [("mark", param("sap")), ("ward", int(100))] {
        let data = ModifierData {
            shield: Some(shield),
            ..ModifierData::default()
        };
        Stats::load_modifier(&mut game, PackageIndex::MODE, name, &data, None);
    }
    (game, fighter)
}

#[test]
fn a_weapons_on_hit_list_follows_each_attack_that_reaches_its_target() {
    // A melee attack on a target 1 m out strikes as its windup of no ticks ends, in tick 0; a
    // bolt launched then flies 1 m a tick from tick 1 and reaches a target 4 m out in tick 4; a
    // cast whose script
    // calls `ctx.attack_hit` strikes with the caster's weapon in tick 0. Each deals 40, 500 → 460;
    // then its list shields the target by `mark`, from the attacker with the weapon's `sap` of
    // 40, at once, and queues its `bite` of 10 + 0.5 × 40 = 30 at the end of the pass, which the
    // shield absorbs: 460 left, and 10 of the shield. An extra attack takes the first weapon
    // whose filter selects its target: past a first weapon for allies alone, which would mark
    // nothing, the sapper still strikes.
    let extra = "fn on_resolve(ctx, caster, target) { ctx.attack_hit(target); }";
    for (row, ranged, by_cast, hits_in) in [
        ("melee", false, false, 0),
        ("ranged", true, false, 4),
        ("extra", false, true, 0),
        ("extra past a weapon for allies", false, true, 0),
    ] {
        let (mut game, fighter) = weapon_match();
        let weapon = Abilities::load_weapon(&mut game, "sapper", &sapper(ranged));
        let for_allies = (row == "extra past a weapon for allies").then(|| {
            let data = ActionData {
                keys: ActionKeys {
                    targeting: Targeting::Unit(vec![FilterData::parse("allies").unwrap()]),
                    ..sapper(false).keys
                },
                on_hit: Vec::new(),
                ..sapper(false)
            };
            Abilities::load_weapon(&mut game, "salve", &data)
        });
        let out = if ranged { 4 } else { 1 };
        let target = Spawn::named(&game, "combatant", (out, 0, 0))
            .team(Team::new(1))
            .place(&mut game);
        let attacker = if by_cast {
            let data = ActionData {
                keys: ActionKeys {
                    range: Some(Ranked::One(RangeField::Range(ActionRange::meters(
                        Num::int(5),
                    )))),
                    ..Abilities::strike().keys
                },
                ..Abilities::strike()
            };
            let cast = Abilities::load(&mut game, "swing", &data, extra);
            let weapons = for_allies.into_iter().chain([weapon]);
            let slots = TimedSlots::new(ActionSlots::new(
                [(cast, SlotKind::new(0), Rank::new(1))]
                    .into_iter()
                    .chain(weapons.map(|weapon| (weapon, SlotKind::new(1), Rank::new(1)))),
            ));
            let caster = Spawn::of(fighter, Vec3::ZERO).parts(slots).place(&mut game);
            Abilities::cast(&mut game, caster, ActionTarget::Unit(target));
            caster
        } else {
            let slots =
                TimedSlots::new(ActionSlots::new([(weapon, SlotKind::new(0), Rank::new(1))]));
            let attacker = Spawn::of(fighter, Vec3::ZERO).parts(slots).place(&mut game);
            ProgressDues::change_unit(&mut game, attacker, |progress, dues| {
                progress
                    .set_attack_target(Some(AttackTarget::ordered(AttackAim::Enemy(target))), dues);
            });
            attacker
        };
        if by_cast {
            assert_eq!(Abilities::failed_calls(&mut game), [], "{row}");
        }
        while game.now() < Tick::new(hits_in) {
            assert_eq!(
                (
                    Stats::health(&game, target),
                    Abilities::mark(&game, target, attacker)
                ),
                (500, None),
                "{row} before its hit"
            );
            game.step();
            assert_eq!(Abilities::failed_calls(&mut game), [], "{row}");
        }
        if !by_cast {
            game.step();
            assert_eq!(Abilities::failed_calls(&mut game), [], "{row}");
        }
        assert_eq!(
            (
                Stats::health(&game, target),
                Abilities::mark(&game, target, attacker)
            ),
            (460, Some(Num::int(10))),
            "{row}"
        );
    }
}

/// `damage` true damage of `amount`.
fn true_of(amount: Number) -> Box<dyn ListedEffect> {
    Box::new(DamageEffectData {
        amount,
        kind: DeclaredName::new("true").unwrap(),
        death: None,
    })
}

/// A launch of `area` with its lists `on_hit` and `on_end`.
fn launch(area: &str, on_hit: Vec<EffectData>, on_end: Vec<EffectData>) -> Box<dyn ListedEffect> {
    Box::new(LandEffectData {
        area: DeclaredName::new(area).unwrap(),
        lists: LaunchLists { on_hit, on_end },
    })
}

#[test]
fn a_launch_lands_its_area_where_it_reaches_and_runs_the_lists_it_holds_once_each() {
    // A cannon within 2 m, of no windup, whose `on_hit` launches a blast, which deals its `splash`
    // param, half the attacker's 40 attack damage, 20, to each enemy within 2 m, and whose
    // `on_end` launches a ring where the attacker stands, which deals 5 to each enemy within
    // 2 m of it.
    let (mut game, fighter) = weapon_match();
    let ring = launch(
        "ring",
        vec![effect(true_of(int(5)), EffectTo::Reached)],
        Vec::new(),
    );
    let blast = launch(
        "blast",
        vec![effect(true_of(param("splash")), EffectTo::Reached)],
        vec![effect(ring, EffectTo::Source)],
    );
    let splash = scaling(
        Ranked::One(Num::ZERO),
        0,
        &[("attack_damage", Num::HALF)],
        &[],
    );
    let cannon = ActionData {
        keys: ActionKeys {
            params: BTreeMap::from([(DeclaredName::new("splash").unwrap(), splash)]),
            ..sapper(false).keys
        },
        on_hit: vec![effect(blast, EffectTo::Reached)],
        ..sapper(false)
    };
    let weapon = Abilities::load_weapon(&mut game, "cannon", &cannon);
    let attacker = Spawn::of(fighter, Vec3::ZERO)
        .parts(TimedSlots::new(ActionSlots::new([(
            weapon,
            SlotKind::new(0),
            Rank::new(1),
        )])))
        .place(&mut game);
    let [target, near, far] = [1, 2, 4].map(|x| {
        let position = Vec3::from((Num::int(x) + Num::HALF * i64::from(x == 2), 0, 0));
        Spawn::named(&game, "combatant", position)
            .team(Team::new(1))
            .place(&mut game)
    });
    ProgressDues::change_unit(&mut game, attacker, |progress, dues| {
        progress.set_attack_target(Some(AttackTarget::ordered(AttackAim::Enemy(target))), dues);
    });
    // Tick 0: the attack deals 40 in Resolve, and its list launches the blast on the target,
    // 1 m out, which lands then. Tick 1: the blast triggers in Hit, a tick after it landed; it
    // reaches the target and the unit 1.5 m past it, not the one 3 m past, and deals 20 to each;
    // it ends at its trigger, and its `on_end` lands the ring on the attacker in that Hit. Tick
    // 2: the ring reaches the target, 1 m from the attacker, alone, and deals 5. Each list runs
    // once: the next attack is 30 ticks after the first.
    let mut lives = Vec::new();
    for _ in 0..5 {
        game.step();
        lives.push([target, near, far].map(|id| Stats::health(&game, id)));
    }
    assert_eq!(Abilities::failed_calls(&mut game), []);
    assert_eq!(
        lives,
        [
            [460, 500, 500],
            [440, 480, 500],
            [435, 480, 500],
            [435, 480, 500],
            [435, 480, 500],
        ]
    );
    let mut areas = game.query::<&Area>();
    assert_eq!(areas.iter(&game).count(), 0);

    // The attacker despawns after tick 0, as a dead creep does: the blast it launched still
    // triggers in tick 1, and its `on_end` launches the ring where the gone attacker would stand,
    // which lands nothing, as an area whose source is gone does.
    let (mut game, fighter) = weapon_match();
    let weapon = Abilities::load_weapon(&mut game, "cannon", &cannon);
    let attacker = Spawn::of(fighter, Vec3::ZERO)
        .parts(TimedSlots::new(ActionSlots::new([(
            weapon,
            SlotKind::new(0),
            Rank::new(1),
        )])))
        .place(&mut game);
    let target = Spawn::named(&game, "combatant", (1, 0, 0))
        .team(Team::new(1))
        .place(&mut game);
    ProgressDues::change_unit(&mut game, attacker, |progress, dues| {
        progress.set_attack_target(Some(AttackTarget::ordered(AttackAim::Enemy(target))), dues);
    });
    game.step();
    let entity = game.unit_entity(attacker);
    game.despawn(entity);
    let mut lives = Vec::new();
    for _ in 0..3 {
        game.step();
        lives.push(Stats::health(&game, target));
    }
    // The blast's splash of 0 + 0.5 × the attack damage of a source that is gone, which has no
    // stats, is 0: the target keeps the 460 the attack left it, in every tick, and no call fails.
    assert_eq!(Abilities::failed_calls(&mut game), []);
    assert_eq!(lives, [460, 460, 460]);
    let mut areas = game.query::<&Area>();
    assert_eq!(areas.iter(&game).count(), 0);
}

/// A blast's `on_hit` list spawns a fighter on what it reaches, of the attacker's allegiance as
/// it struck: the attacker despawned after tick 0, as a dead creep does, so its row is gone as
/// the blast triggers in tick 1, and the spawn holds its team and player still.
#[test]
fn a_list_spawns_for_its_attacker_once_the_attacker_is_gone() {
    let (mut game, fighter) = weapon_match();
    let spawn: Box<dyn ListedEffect> = Box::new(SpawnEffectData {
        count: None,
        scatter: None,
        unit_type: DeclaredName::new("fighter").unwrap(),
        team: None,
        duration_ms: None,
        duration_ms_max: None,
        dies: false,
        stick: None,
        tethered: None,
        border: None,
        clear: None,
        inherits: None,
        inside: None,
        open_within: None,
        turned: false,
    });
    let blast = launch("blast", vec![effect(spawn, EffectTo::Reached)], Vec::new());
    let cannon = ActionData {
        on_hit: vec![effect(blast, EffectTo::Reached)],
        ..sapper(false)
    };
    let weapon = Abilities::load_weapon(&mut game, "cannon", &cannon);
    let attacker = Spawn::of(fighter, Vec3::ZERO)
        .parts(TimedSlots::new(ActionSlots::new([(
            weapon,
            SlotKind::new(0),
            Rank::new(1),
        )])))
        .place(&mut game);
    let target = Spawn::named(&game, "combatant", (1, 0, 0))
        .team(Team::new(1))
        .place(&mut game);
    ProgressDues::change_unit(&mut game, attacker, |progress, dues| {
        progress.set_attack_target(Some(AttackTarget::ordered(AttackAim::Enemy(target))), dues);
    });
    let allegiance = game.allegiance_of(attacker).unwrap();
    game.step();
    let entity = game.unit_entity(attacker);
    game.despawn(entity);
    game.step();
    assert_eq!(Abilities::failed_calls(&mut game), []);
    let mut fighters = game.query::<(&StableId, &UnitType)>();
    let spawned = fighters
        .iter(&game)
        .filter(|&(_, &unit_type)| unit_type == fighter)
        .map(|(&id, _)| id)
        .collect::<Vec<_>>();
    assert_eq!(spawned.len(), 1);
    assert_eq!(game.allegiance_of(spawned[0]), Some(allegiance));
}

/// A weapon's `on_end` spawns a fighter where its shot ends, of the attacker's allegiance, and
/// not before (04-capabilities/combat.md, A weapon's end may run a list;
/// 04-capabilities/actions.md, An end reaches its point): a ranged weapon's bolt, launched as the
/// windup of no ticks ends in tick 0, flies 1 m a tick from tick 1 and ends on its target 4 m out
/// in tick 4, at the target's place; a shot of no projectile ends at its target 1 m out as it
/// strikes, in tick 0, or, of a weapon of 10 m a second, as its hit lands ⌈1 m × 30 Hz / 10⌉ = 3
/// ticks later, in tick 3; and a pulse of its unit's place, of no delay, whose splash of 2 m reaches
/// the target, ends there as it fires, in tick 0.
#[test]
fn a_weapons_end_spawns_where_its_shot_ends() {
    enum Shot {
        Bolt,
        Strike,
        Slow,
        Pulse,
    }
    let ended_of = |shot: Shot| {
        let (mut game, fighter) = weapon_match();
        let spawn: Box<dyn ListedEffect> = Box::new(SpawnEffectData {
            count: None,
            scatter: None,
            unit_type: DeclaredName::new("fighter").unwrap(),
            team: None,
            duration_ms: None,
            duration_ms_max: None,
            dies: false,
            stick: None,
            tethered: None,
            border: None,
            clear: None,
            inherits: None,
            inside: None,
            open_within: None,
            turned: false,
        });
        let mut cannon = ActionData {
            on_end: vec![effect(spawn, EffectTo::Reached)],
            ..sapper(matches!(shot, Shot::Bolt))
        };
        // A pulse at its unit's place splashes, by its rule.
        match shot {
            Shot::Bolt | Shot::Strike => {}
            Shot::Slow => {
                cannon.section = Box::new(AttackData {
                    speed: Speed::new(Num::int(10)),
                    ..stat_attack()
                });
            }
            Shot::Pulse => {
                let enemies = FilterData::parse("enemies").unwrap();
                let splash = SplashData::new(Num::int(2), enemies, true);
                cannon.section = Box::new(AttackData {
                    splash,
                    ..stat_attack()
                });
            }
        }
        let weapon = Abilities::load_weapon(&mut game, "cannon", &cannon);
        let (target_x, ends) = match shot {
            Shot::Bolt => (4, 4),
            Shot::Slow => (1, 3),
            Shot::Strike | Shot::Pulse => (1, 0),
        };
        let attacker = match shot {
            Shot::Pulse => {
                let pulse = Pulse {
                    action: weapon,
                    delay: Ticks::ZERO,
                    swell: None,
                    spread: None,
                    aim: PulseAim::Place,
                };
                Units::give_type(&mut game, fighter, Pulses::from([pulse]));
                Spawn::of(fighter, Vec3::ZERO).place(&mut game)
            }
            Shot::Bolt | Shot::Strike | Shot::Slow => Spawn::of(fighter, Vec3::ZERO)
                .parts(TimedSlots::new(ActionSlots::new([(
                    weapon,
                    SlotKind::new(0),
                    Rank::new(1),
                )])))
                .place(&mut game),
        };
        let target = Spawn::named(&game, "combatant", (target_x, 0, 0))
            .team(Team::new(1))
            .place(&mut game);
        if !matches!(shot, Shot::Pulse) {
            ProgressDues::change_unit(&mut game, attacker, |progress, dues| {
                let aim = AttackTarget::ordered(AttackAim::Enemy(target));
                progress.set_attack_target(Some(aim), dues);
            });
        }
        let spawned = |game: &mut Match| {
            let mut fighters = game.query::<(&StableId, &UnitType, &Position)>();
            fighters
                .iter(game)
                .filter(|&(&id, &unit_type, _)| unit_type == fighter && id != attacker)
                .map(|(&id, _, position)| (id, position.get()))
                .collect::<Vec<_>>()
        };
        game.steps(ends);
        assert_eq!(spawned(&mut game), []);
        game.step();
        assert_eq!(Abilities::failed_calls(&mut game), []);
        let ended = spawned(&mut game);
        assert_eq!(ended.len(), 1);
        assert_eq!(game.allegiance_of(ended[0].0), game.allegiance_of(attacker));
        ended[0].1
    };
    assert_eq!(ended_of(Shot::Bolt), Vec3::from((4, 0, 0)));
    assert_eq!(ended_of(Shot::Strike), Vec3::from((1, 0, 0)));
    assert_eq!(ended_of(Shot::Slow), Vec3::from((1, 0, 0)));
    assert_eq!(ended_of(Shot::Pulse), Vec3::ZERO);
}

/// A spawn on open ground stands at its point when a walker of its type may stand in its cell,
/// else at the center of the nearest cell it may stand in within its reach, else at its point
/// (04-capabilities/actions.md, A spawn may stand on open ground).
#[test]
fn a_spawn_on_open_ground_moves_off_a_wall_within_its_reach() {
    // Cells of 1 m from (−10, −10) to (10, 10), a wall over x from −2 to 2, and troopers of a
    // quarter meter, which may stand in a cell whose center lies 0.25 m or more off the wall:
    // columns from x = −2 to 2 are blocked, and the nearest open centers to (1.25, 0.75), in the
    // wall, are (2.5, 0.5), 1.25 m off on x and 0.25 on z, √1.625 ≈ 1.27 m away, and (−2.5, 0.5),
    // 3.76 m away.
    let spawned_at = |aim: (Num, Num), open_within: Option<i64>| {
        let declared = [
            Capability::Stats,
            Capability::Combat,
            Capability::Abilities,
            Capability::Navigation,
        ];
        let mut game = Abilities::match_of(ScriptLimits::ROOMY, &declared);
        let trooper = Units::load_type(
            &mut game,
            TypeScope::Mode,
            "trooper",
            &UnitTypeCore::default(),
        );
        let walker = Walker {
            layer: Layer::FIRST,
            radius: Distance::new(Num::from_bits(Num::ONE.to_bits() / 4)).unwrap(),
            tramples: false,
            surfaces: Surfaces::FIRST,
        };
        let wall = Wall {
            layer: Layer::FIRST,
            surface: None,
            area: Polygon::new([[-2, -10], [2, -10], [2, 10], [-2, 10]].map(|at| at.map(Num::int)))
                .unwrap(),
        };
        Navigation::load_walled(&mut game, Num::ONE, [-10, -10], [10, 10], [walker], &[wall]);
        Units::give_type(&mut game, trooper, walker);
        let spawn: Box<dyn ListedEffect> = Box::new(SpawnEffectData {
            count: None,
            scatter: None,
            unit_type: DeclaredName::new("trooper").unwrap(),
            team: None,
            duration_ms: None,
            duration_ms_max: None,
            dies: false,
            stick: None,
            tethered: None,
            border: None,
            clear: None,
            inherits: None,
            inside: None,
            open_within: open_within.map(Num::int),
            turned: false,
        });
        let drop = ActionData {
            on_resolve: vec![effect(spawn, EffectTo::Reached)],
            ..ActionData::of(Targeting::Point, CastData::default())
        };
        let drop = Abilities::load_weapon(&mut game, "drop", &drop);
        let caster = Spawn::named(&game, "caster", (8, 0, 8))
            .parts(Abilities::caster_parts(drop, 1))
            .place(&mut game);
        game.step();
        let (x, z) = aim;
        Abilities::cast(
            &mut game,
            caster,
            ActionTarget::Point(Vec3::new(x, Num::ZERO, z)),
        );
        game.step();
        assert_eq!(Abilities::failed_calls(&mut game), []);
        let mut troopers = game.query::<(&UnitType, &Position)>();
        let spawned: Vec<Vec3> = troopers
            .iter(&game)
            .filter(|&(&unit_type, _)| unit_type == trooper)
            .map(|(_, position)| position.get())
            .collect();
        assert_eq!(spawned.len(), 1);
        spawned[0]
    };
    let quarters = |x: i64, z: i64| {
        let quarter = Num::from_bits(Num::ONE.to_bits() / 4);
        (quarter * Num::int(x), quarter * Num::int(z))
    };
    let at = |(x, z): (Num, Num)| Vec3::new(x, Num::ZERO, z);
    let in_wall = quarters(5, 3);
    // Within 5 m, it stands at the nearest open center; within 1 m, short of it, and with no
    // reach, at its point in the wall.
    assert_eq!(spawned_at(in_wall, Some(5)), at(quarters(10, 2)));
    assert_eq!(spawned_at(in_wall, Some(1)), at(in_wall));
    assert_eq!(spawned_at(in_wall, None), at(in_wall));
    // At (5.25, 0.75), whose cell is open, it stands at its point, not its cell's center.
    let open = quarters(21, 3);
    assert_eq!(spawned_at(open, Some(5)), at(open));
}

/// A spawn of a count makes its units at its point, or, scattered, each at the first point of its
/// rings free of bodies (04-capabilities/actions.md, A spawn may count and scatter): the bolt ends
/// on its target 4 m out in tick 4, and three fighters spawn there; scattered on rings 1 apart from
/// 2 m out to 4, each stands on a ring, clear of the target's body and of the others by the gap.
#[test]
fn a_spawn_makes_its_count_at_its_point_or_scattered_clear_of_bodies() {
    let spawned_of = |scatter: Option<SpawnScatter>| {
        let (mut game, fighter) = weapon_match();
        let spawn: Box<dyn ListedEffect> = Box::new(SpawnEffectData {
            count: NonZeroU16::new(3),
            scatter,
            unit_type: DeclaredName::new("fighter").unwrap(),
            team: None,
            duration_ms: None,
            duration_ms_max: None,
            dies: false,
            stick: None,
            tethered: None,
            border: None,
            clear: None,
            inherits: None,
            inside: None,
            open_within: None,
            turned: false,
        });
        let cannon = ActionData {
            on_end: vec![effect(spawn, EffectTo::Reached)],
            ..sapper(true)
        };
        let weapon = Abilities::load_weapon(&mut game, "cannon", &cannon);
        let attacker = Spawn::of(fighter, Vec3::ZERO)
            .parts(TimedSlots::new(ActionSlots::new([(
                weapon,
                SlotKind::new(0),
                Rank::new(1),
            )])))
            .place(&mut game);
        let target = Spawn::named(&game, "combatant", (4, 0, 0))
            .team(Team::new(1))
            .place(&mut game);
        ProgressDues::change_unit(&mut game, attacker, |progress, dues| {
            progress.set_attack_target(Some(AttackTarget::ordered(AttackAim::Enemy(target))), dues);
        });
        game.steps(5);
        assert_eq!(Abilities::failed_calls(&mut game), []);
        let body = game.get::<Body>(game.unit_entity(target)).copied();
        let bound = body.map_or(Num::ZERO, |body| body.shape().bound());
        let mut fighters = game.query::<(&StableId, &UnitType, &Position)>();
        let spawned: Vec<Vec3> = fighters
            .iter(&game)
            .filter(|&(&id, &unit_type, _)| unit_type == fighter && id != attacker)
            .map(|(_, _, position)| position.get())
            .collect();
        (spawned, bound)
    };
    let center = Vec3::from((4, 0, 0));
    let (at_point, _) = spawned_of(None);
    assert_eq!(at_point, [center; 3]);
    let scatter = SpawnScatter {
        near: [Num::int(2), Num::int(2)],
        far: Num::int(4),
        gap: Num::ONE,
    };
    let (scattered, bound) = spawned_of(Some(scatter));
    assert_eq!(scattered.len(), 3);
    // Each stands on a ring of 2, 3 or 4 m: its distance is a whole number of meters, off by
    // at most the rounding of the angle's sine and cosine, each once to 2⁻²⁴, times at most 4.
    let rounding = Num::from_bits(1 << 4);
    for &point in &scattered {
        let distance = center.distance(point);
        let ring = Num::int(distance.round());
        assert!(
            (distance - ring).abs() <= rounding,
            "{point:?} at {distance:?}"
        );
        assert!([2, 3, 4].map(Num::int).contains(&ring), "{point:?}");
        // Clear of the target's body by the gap: its distance past the body's bound and 1.
        assert!(distance > bound + scatter.gap, "{point:?}");
    }
    for (at, &point) in scattered.iter().enumerate() {
        for &other in &scattered[at + 1..] {
            assert!(!point.within(other, scatter.gap), "{point:?} and {other:?}");
        }
    }
}

#[test]
fn a_weapons_list_runs_one_link_down_for_each_attack_that_reaches_a_living_target() {
    // Attacks of 40 by the sapper, queued straight into the pass: on a living target at depth 0,
    // and at depth 14, the list runs at depths 1 and 15, as above; on a target whose tags block
    // damage, or at zero life, the attack does nothing and no list follows; at depth 15 the list
    // would run at 16, past the chain's limit, so it fails, recorded for the attacker, and
    // applies nothing. A target warded by 100 takes nothing of the attack, all absorbed, and the
    // list still follows: its mark of 40 holds, and the bite of 30 comes off one of the shields.
    let (mut game, fighter) = weapon_match();
    let weapon = Abilities::load_weapon(&mut game, "sapper", &sapper(false));
    let attacker = Spawn::of(fighter, Vec3::ZERO)
        .parts(TimedSlots::new(ActionSlots::new([(
            weapon,
            SlotKind::new(0),
            Rank::new(1),
        )])))
        .place(&mut game);
    let mut target = |x| {
        Spawn::named(&game, "combatant", (x, 0, 0))
            .team(Team::new(1))
            .place(&mut game)
    };
    let [living, blocked, spent, deep, deepest, warded] = [1, 2, 3, 4, 5, 6].map(&mut target);
    // A tick first, whose stats derive each new unit's tags, as for every unit that spawns: the
    // blocked target's tags, set after it, stay.
    game.step();
    Units::set_blocks(&mut game, blocked, &[Block::Damage]);
    game.part_mut::<Life>(spent).take(Num::int(500));
    Abilities::give_from(&mut game, warded, warded, "ward");
    let allegiance = game.allegiance_of(attacker).unwrap();
    let attack = |target, depth| Damage {
        source: Some(attacker),
        target,
        amount: Num::int(40),
        kind: DamageKind::new(0),
        cause: DamageCause::Attack {
            roll: Num::ZERO,
            rank: Rank::FIRST,
            allegiance,
        },
        action: Some(weapon),
        depth,
        hit: None,
    };
    for (target, depth) in [
        (living, 0),
        (blocked, 0),
        (spent, 0),
        (deep, 14),
        (deepest, 15),
        (warded, 0),
    ] {
        DamagePass::queue(&mut game, PassEntry::Damage(attack(target, depth)));
    }
    game.step();
    let shields =
        [living, blocked, spent, deep, deepest].map(|id| Abilities::mark(&game, id, attacker));
    let marked = Some(Num::int(10));
    assert_eq!(shields, [marked, None, None, marked, None]);
    let lives = [living, blocked, spent, deep, deepest, warded].map(|id| Stats::health(&game, id));
    assert_eq!(lives, [460, 500, 0, 460, 460, 500]);
    assert_eq!(Abilities::mark(&game, warded, attacker), marked);
    let failed = FailedCall {
        id: Some(attacker),
        hook: Release::hook("on_hit"),
        kind: FailureKind::Api(ApiError::ChainTooDeep),
    };
    assert_eq!(Abilities::failed_calls(&mut game), [failed]);
}
