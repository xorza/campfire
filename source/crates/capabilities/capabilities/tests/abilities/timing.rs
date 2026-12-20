use std::collections::BTreeMap;
use std::num::{NonZeroU8, NonZeroUsize};

use bevy_ecs::system::SystemState;
use campfire_abilities::internals::MANA;
use campfire_abilities::*;
use campfire_actions::internals::LooseDues;
use campfire_actions::{
    ActionBook, ActionData, ActionKeys, ActionProgress, ActionRange, ActionSlots, ActionTarget,
    Actions, ChannelData, ChannelPaysData, ChargeRule, ChargeUpData, ChargesData, CooldownHolder,
    EffectData, EffectTo, InProgress, OrderPhase, PlayerCooldowns, ProgressDues, PublicTimer,
    PublicTimers, RangeField, SecondCost, ShareCost, SlotKind, SlotTime, SlotTimes, SlotsMut,
    StartedOrder, Targeting, TimedSlots, Toggle,
};
use campfire_capabilities::internals::*;
use campfire_capabilities::{Match, Order, Release};
use campfire_combat::{Combat, DamageEffectData};
use campfire_common::{DeclaredName, PlayerSlot, Tick, Ticks};
use campfire_declarations::Role;
use campfire_declarations::internals::BookLoad;
use campfire_math::{Num, Rng, RngStream, Vec3};
use campfire_navigation::{Navigation, Paths};
use campfire_orders::{HeldOrder, OrderDropCause, Orders, OrdersDirective, Resetting, UnitOrder};
use campfire_players::{DroppedOrders, PlayersWorld};
use campfire_production::{StartChecks, StartCost};
use campfire_progression::{Experience, TrackBook, TrackSet};
use campfire_script::FailureKind;
use campfire_script::internals::FailedCall;
use campfire_script::{BudgetOf, CapabilityRefusal, ScriptBudgets, ScriptLimits, ScriptLimitsData};
use campfire_sim::internals::SimWorldInternals;
use campfire_sim::{
    Capability, DueIndex, Position, SimComponent, SimRng, SimTick, SimWorld, StableId,
};
use campfire_stats::{ModifierData, Modifiers, Pools, Stats};
use campfire_units::internals::Spawn;
use campfire_units::{
    Dead, GroundPoint, Life, MoveStep, Owner, Unfinished, UnitTypeCore, Units, UnitsWorld,
};
use campfire_values::{
    ActionStart, Block, FilterData, Number, PackageIndex, PackagePath, Param, Rank, Ranked,
    ResourceId, Scalar, Team, TrackId,
};

use crate::abilities::{LASH_OUT, STRIKE, abilities_match, cost, int, lash_out};

#[test]
fn charges_are_spent_one_a_cast_and_come_back_one_at_a_time() {
    // With combat and without, as a cast draws its charges in any match.
    charges_come_back(&[Capability::Stats, Capability::Combat, Capability::Abilities]);
    charges_come_back(&[Capability::Stats, Capability::Abilities]);
}

/// The charges of a match of `declared`, as the test says.
fn charges_come_back(declared: &[Capability]) {
    // Step: 3 charges, one back each 1000 ms, 30 ticks at 30 a second, and a lockout of 100 ms,
    // 3 ticks, between two casts; 10 mana a cast. Refill gives Step a charge and takes 500 ms,
    // 15 ticks, off the time to its next; Dud has no charges to give.
    let mut game = Abilities::match_of(ScriptLimits::ROOMY, declared);
    Abilities::load_stats(&mut game);
    let plain = || ActionData {
        keys: ActionKeys {
            script: Some(PackagePath::parse("cast.rhai").unwrap()),
            ..ActionData::of(Targeting::None, CastData::default()).keys
        },
        ..ActionData::of(Targeting::None, CastData::default())
    };
    let step = ActionData {
        keys: ActionKeys {
            charges: Some(ChargesData {
                max: Ranked::One(int(3)),
                recharge_ms: Ranked::One(int(1000)),
            }),
            cooldown_ms: Some(Ranked::One(int(100))),
            cost: cost("mana", int(10)),
            ..plain().keys
        },
        ..plain()
    };
    let idle = "fn on_resolve(ctx, caster, target) {}";
    let step = Abilities::load(&mut game, "step", &step, idle);
    let refill = r#"fn on_resolve(ctx, caster, target) {
        ctx.add_charge(caster, "step");
        ctx.cut_cooldown(caster, "step", 500);
    }"#;
    let refill = Abilities::load(&mut game, "refill", &plain(), refill);
    let dud = r#"fn on_resolve(ctx, caster, target) { ctx.add_charge(caster, "dud"); }"#;
    let dud = Abilities::load(&mut game, "dud", &plain(), dud);
    let caster = Spawn::named(&game, "caster", Vec3::ZERO)
        .parts((
            Owner::new(PlayerSlot::new(0)),
            TimedSlots::new(ActionSlots::new([
                (step, SlotKind::new(0), Rank::new(1)),
                (refill, SlotKind::new(0), Rank::new(1)),
                (dud, SlotKind::new(0), Rank::new(1)),
            ])),
        ))
        .place(&mut game);
    let charges = |game: &Match| {
        let charges = Abilities::time(game, caster).charges.unwrap();
        (charges.count, charges.next.get())
    };
    let held = |game: &Match| (charges(game), Abilities::pool(game, caster));
    let order = |game: &mut Match, slot| {
        ProgressDues::change_unit(game, caster, |progress, dues| {
            progress.order(slot, ActionTarget::None, dues);
        });
        game.step();
    };
    // Tick 0: full, then one spent: the next comes back 30 ticks later. Tick 1 is in the lockout.
    Abilities::cast(&mut game, caster, ActionTarget::None);
    assert_eq!(held(&game), ((2, 30), 90));
    Abilities::cast(&mut game, caster, ActionTarget::None);
    assert_eq!(held(&game), ((2, 30), 90));
    // Ticks 3 and 6 spend the other two; tick 9 finds none, and spends nothing.
    game.run_until(3);
    Abilities::cast(&mut game, caster, ActionTarget::None);
    game.run_until(6);
    Abilities::cast(&mut game, caster, ActionTarget::None);
    assert_eq!(charges(&game), (0, 30));
    game.run_until(9);
    Abilities::cast(&mut game, caster, ActionTarget::None);
    assert_eq!(held(&game), ((0, 30), 70));
    // Tick 10: Refill gives one back and brings the next to tick 15.
    order(&mut game, 1);
    assert_eq!(charges(&game), (1, 15));
    // One a recharge: in tick 15, then 45, and none past the most from tick 75.
    game.run_until(15);
    game.step();
    assert_eq!(charges(&game), (2, 45));
    game.run_until(45);
    game.step();
    assert_eq!(charges(&game), (3, 75));
    game.run_until(200);
    assert_eq!(charges(&game), (3, 75));
    assert_eq!(Abilities::failed_calls(&mut game), []);
    // Refill at full adds none; Dud names an ability with no charges, and fails.
    order(&mut game, 1);
    assert_eq!(charges(&game).0, 3);
    order(&mut game, 2);
    let failed = Abilities::failed_calls(&mut game);
    assert_eq!(failed.len(), 1);
    assert_eq!(
        failed[0].kind,
        FailureKind::Api(AbilitiesRefusal::NoCharges.refused())
    );
    // A unit that holds Step unlearned has no charges for Refill to add to.
    let learner = Spawn::named(&game, "caster", (5, 0, 0))
        .parts((
            Owner::new(PlayerSlot::new(0)),
            TimedSlots::new(ActionSlots::new([
                (step, SlotKind::new(0), Rank::new(0)),
                (refill, SlotKind::new(0), Rank::new(1)),
            ])),
        ))
        .place(&mut game);
    ProgressDues::change_unit(&mut game, learner, |progress, dues| {
        progress.order(1, ActionTarget::None, dues);
    });
    game.step();
    let unlearned = game.part::<ActionSlots>(learner).slot(0).unwrap();
    let time = game.part::<SlotTimes>(learner).slot(0).unwrap();
    assert_eq!((unlearned.rank, time.charges), (None, None));
    assert_eq!(Abilities::failed_calls(&mut game), []);
    // A slot gives its charges from the book, in a match with no progression: Step's 3 a rank,
    // back in 30 ticks; none for Refill, which has none, nor for Step unlearned.
    let book = game.resource::<ActionBook>();
    let slots = game.part::<ActionSlots>(caster);
    let rule = ChargeRule {
        max: NonZeroU8::new(3).unwrap(),
        recharge: Ticks::new(30),
    };
    let [step, refill] = [0, 1].map(|slot| slots.slot(slot).unwrap().charge_rule(book));
    assert_eq!((step, refill), (Some(rule), None));
    assert_eq!(unlearned.charge_rule(book), None);
}

#[test]
fn a_client_predicts_a_resolved_casts_slot_as_the_server_resolves_it() {
    // One caster casts, a tick each from tick 0: Step, of 3 charges back in 1000 ms, 30 ticks,
    // and a cooldown of 100 ms, 3 ticks; Aura, a toggle that pays each second; then Drain, a
    // channel of 300 ms that ticks each 100 ms. The server resolves each cast, and a client,
    // with no script, predicts it: after each tick their slots are alike.
    let declared = [Capability::Stats, Capability::Combat, Capability::Abilities];
    let cast = || ActionData::of(Targeting::None, CastData::default());
    let step = ActionData {
        keys: ActionKeys {
            charges: Some(ChargesData {
                max: Ranked::One(int(3)),
                recharge_ms: Ranked::One(int(1000)),
            }),
            cooldown_ms: Some(Ranked::One(int(100))),
            ..cast().keys
        },
        ..cast()
    };
    let aura = ActionData {
        keys: ActionKeys {
            toggle: Some(Toggle::CostPerSecond(BTreeMap::new())),
            ..cast().keys
        },
        ..cast()
    };
    let drain = ActionData {
        keys: ActionKeys {
            channel: Some(ChannelData {
                duration_ms: Some(Ranked::One(int(300))),
                tick_ms: Ranked::One(int(100)),
                damage_interrupts: false,
                windup_spread: None,
                wind_down_ms: None,
                pays: None,
            }),
            ..cast().keys
        },
        ..cast()
    };
    let caster = |game: &mut Match| {
        let actions = [("step", &step), ("aura", &aura), ("drain", &drain)];
        let slots = actions.map(|(name, data)| {
            let action = Actions::load(game, PackageIndex::MODE, name, data, None, 1).unwrap();
            (action, SlotKind::new(0), Rank::new(1))
        });
        let unit_type = Units::load_next_type(game, &UnitTypeCore::default());
        let slots = TimedSlots::new(ActionSlots::new(slots));
        Spawn::of(unit_type, Vec3::ZERO).parts(slots).place(game)
    };
    let mut server = Match::builder(&declared).build();
    let mut client = Match::builder(&declared).role(Role::Rules).build();
    let on_server = caster(&mut server);
    let on_client = caster(&mut client);
    for slot in 0..3 {
        for (game, id) in [(&mut server, on_server), (&mut client, on_client)] {
            ProgressDues::change_unit(game, id, |progress, dues| {
                progress.order(slot, ActionTarget::None, dues);
            });
            game.step();
        }
        let slots = server.part::<ActionSlots>(on_server);
        assert_eq!(slots, client.part::<ActionSlots>(on_client), "slot {slot}");
        let times = server.part::<SlotTimes>(on_server);
        assert_eq!(times, client.part::<SlotTimes>(on_client), "slot {slot}");
    }
    // Step spent a charge in tick 0, its next back in tick 30, and is ready from tick 3; Aura,
    // cast in tick 1, is on; Drain, cast in tick 2, channels from tick 3, ticking in tick 6, to
    // tick 12.
    let times = server.part::<SlotTimes>(on_server);
    let step = times.slot(0).unwrap();
    let charges = step.charges.unwrap();
    assert_eq!(
        (charges.count, charges.next, step.ready_at),
        (2, Tick::new(30), Tick::new(3))
    );
    assert!(times.slot(1).unwrap().toggle);
    let progress = server.part::<ActionProgress>(on_server);
    let Some(InProgress::Channel { next, ends, .. }) = progress.in_progress() else {
        panic!("Drain channels");
    };
    assert_eq!((next, ends), (Tick::new(6), Some(Tick::new(12))));
}

#[test]
fn a_channel_ticks_from_the_tick_after_its_cast_and_an_order_a_stun_a_death_or_its_slot_emptied_cuts_it()
 {
    // Drain: a channel of 300 ms, 9 ticks at 30 a second, that ticks each 100 ms, 3 ticks, at
    // its first rank, each 50 ms at its later ones, and holds Ward, a shield of 100. Each tick's
    // list strikes its target for 1, then its hook for 10; a cut one strikes it for 7.
    let script = r#"
fn on_channel_tick(ctx, caster, target) {
    ctx.damage(target, "true", 10);
}
fn on_interrupt(ctx, caster, target) {
    ctx.damage(target, "true", 7);
}
"#;
    let mut game = abilities_match();
    Abilities::load_stats(&mut game);
    let ward = ModifierData {
        shield: Some(int(100)),
        ..ModifierData::default()
    };
    Stats::load_modifier(&mut game, PackageIndex::MODE, "ward", &ward, None);
    let drain = ActionData {
        keys: ActionKeys {
            script: Some(PackagePath::parse("drain.rhai").unwrap()),
            range: Some(Ranked::One(RangeField::Range(ActionRange::meters(
                Num::int(5),
            )))),
            channel: Some(ChannelData {
                duration_ms: Some(Ranked::One(int(300))),
                tick_ms: Ranked::PerRank(vec![int(100), int(50), int(50), int(50), int(50)]),
                damage_interrupts: false,
                windup_spread: None,
                wind_down_ms: None,
                pays: None,
            }),
            hold: Some(DeclaredName::new("ward").unwrap()),
            ..ActionData::of(
                Targeting::Unit(vec![FilterData::parse("enemies").unwrap()]),
                CastData::default(),
            )
            .keys
        },
        on_channel_tick: vec![EffectData {
            does: Box::new(DamageEffectData {
                amount: int(1),
                kind: DeclaredName::new("true").unwrap(),
                death: None,
            }),
            to: EffectTo::Reached,
        }],
        ..ActionData::of(
            Targeting::Unit(vec![FilterData::parse("enemies").unwrap()]),
            CastData::default(),
        )
    };
    let data = drain;
    let drain = Abilities::load(&mut game, "drain", &data, script);
    Actions::load_effect_lists(&mut game, drain, PackageIndex::MODE, &data);
    let ward = Stats::modifier(&game, PackageIndex::MODE, "ward").unwrap();
    // Cast in tick 0 by a caster at x, an enemy beside it; then `cut` in tick 5, if any.
    let run = |game: &mut Match, x: i16, cut: &dyn Fn(&mut Match, StableId)| {
        let caster = Abilities::caster(game, drain, 1);
        *game.part_mut::<Position>(caster) = Position::from((x, 0, 0));
        let target = Spawn::named(game, "combatant", (x + 1, 0, 0))
            .team(Team::new(1))
            .place(game);
        Abilities::cast(game, caster, ActionTarget::Unit(target));
        let mut seen = Vec::new();
        for tick in 1..=12 {
            if tick == 5 {
                cut(game, caster);
            }
            game.step();
            let entity = game.unit_entity(caster);
            let modifiers = game.get::<Modifiers>(entity).unwrap();
            let held = modifiers.get(ward, Some(caster)).is_some();
            seen.push((Stats::health(game, target), held));
        }
        assert_eq!(Abilities::failed_calls(game), []);
        seen
    };
    // Whole: it runs from tick 1, ticks in ticks 4, 7 and 10, its last at its end, and holds
    // Ward from its first tick's Resolve to its end.
    let whole = run(&mut game, 0, &|_, _| {});
    let health = |seen: &[(i64, bool)]| seen.iter().map(|(health, _)| *health).collect::<Vec<_>>();
    assert_eq!(
        health(&whole),
        [500, 500, 500, 489, 489, 489, 478, 478, 478, 467, 467, 467]
    );
    let held: Vec<bool> = whole.iter().map(|(_, held)| *held).collect();
    assert_eq!(
        held,
        [
            true, true, true, true, true, true, true, true, true, false, false, false
        ]
    );
    // A new order in tick 5 cuts it, after its tick 4: its `on_interrupt` strikes for 7 then, and
    // it ticks no more; so does a stun in tick 5.
    let cut = [500, 500, 500, 489, 482, 482, 482, 482, 482, 482, 482, 482];
    let ordered = run(&mut game, 20, &|game, caster| {
        ProgressDues::change_unit(game, caster, |progress, dues| {
            progress.order(0, ActionTarget::None, dues);
        });
    });
    assert_eq!(health(&ordered), cut);
    let stunned = run(&mut game, 40, &|game, caster| {
        Units::set_blocks(game, caster, &[Block::Cast]);
    });
    assert_eq!(health(&stunned), cut);
    // Death in tick 5's Resolve cuts it too; its `on_interrupt` runs in the next tick's Hit.
    let killed = run(&mut game, 60, &|game, caster| {
        let damage = Num::int(1000);
        Combat::queue_damage(game, None, caster, damage, "true");
    });
    let late = [500, 500, 500, 489, 489, 482, 482, 482, 482, 482, 482, 482];
    assert_eq!(health(&killed), late);
    // A slot emptied in tick 5, as an item sold empties its own, cuts it as an order does: its
    // `on_interrupt` is the action it channeled, which the slot no longer holds.
    let emptied = run(&mut game, 80, &|game, caster| {
        let entity = game.unit_entity(caster);
        ProgressDues::with(game, caster, entity, |game, dues| {
            let mut unit = game.entity_mut(entity);
            let mut held = unit.get_components_mut::<SlotsMut>().unwrap();
            held.fill(0, None, dues);
        });
    });
    assert_eq!(health(&emptied), cut);
    // A rank learned in tick 5 leaves the channel at the rank it began with: it ticks each
    // 100 ms on, as a whole one does, not each 50 ms; and the match as it stands then, with its
    // slot past the channel's rank, restores.
    let learned = run(&mut game, 100, &|game, caster| {
        game.part_mut::<ActionSlots>(caster).learn(0);
        let mut snapshot = Vec::new();
        game.snapshot(&mut snapshot);
        game.restore_in_place(&snapshot).unwrap();
    });
    assert_eq!(health(&learned), health(&whole));
    // An order of a slot an item fills afresh in its tick ends, as what it ordered is gone: it
    // does not go back to its order and start what the slot holds then.
    let caster = Abilities::caster(&mut game, drain, 1);
    *game.part_mut::<Position>(caster) = Position::from((120, 0, 0));
    let target = Spawn::named(&game, "combatant", (121, 0, 0))
        .team(Team::new(1))
        .place(&mut game);
    ProgressDues::change_unit(&mut game, caster, |progress, dues| {
        progress.order(0, ActionTarget::Unit(target), dues);
    });
    let entity = game.unit_entity(caster);
    ProgressDues::with(&mut game, caster, entity, |game, dues| {
        let mut unit = game.entity_mut(entity);
        let mut held = unit.get_components_mut::<SlotsMut>().unwrap();
        held.fill(0, Some(drain), dues);
    });
    game.step();
    assert_eq!(game.part::<ActionProgress>(caster).in_progress(), None);
}

#[test]
fn a_channel_cut_by_an_order_and_the_one_it_ordered_cut_in_the_same_tick_both_interrupt() {
    // Drain channels with no end and strikes its target for 7 as it is cut; Chant channels at
    // once, damage cuts it, and it strikes its target for 3 as it is cut; Jab strikes its target
    // for 5 as it resolves.
    let channel = |script: &str, damage_interrupts| {
        let targeting = || Targeting::Unit(vec![FilterData::parse("enemies").unwrap()]);
        ActionData {
            keys: ActionKeys {
                script: Some(PackagePath::parse(script).unwrap()),
                range: Some(Ranked::One(RangeField::Range(ActionRange::meters(
                    Num::int(5),
                )))),
                channel: Some(ChannelData {
                    duration_ms: None,
                    tick_ms: Ranked::One(int(1000)),
                    damage_interrupts,
                    windup_spread: None,
                    wind_down_ms: None,
                    pays: None,
                }),
                ..ActionData::of(targeting(), CastData::default()).keys
            },
            ..ActionData::of(targeting(), CastData::default())
        }
    };
    let mut game = abilities_match();
    Abilities::load_stats(&mut game);
    let cut = |amount: u8| {
        format!(
            "fn on_interrupt(ctx, caster, target) {{ ctx.damage(target, \"true\", {amount}); }}"
        )
    };
    let drain = channel("drain.rhai", false);
    let drain = Abilities::load(&mut game, "drain", &drain, &cut(7));
    let chant = channel("chant.rhai", true);
    let chant = Abilities::load(&mut game, "chant", &chant, &cut(3));
    let jab = ActionData {
        keys: ActionKeys {
            script: Some(PackagePath::parse("jab.rhai").unwrap()),
            ..channel("jab.rhai", false).keys
        },
        ..channel("jab.rhai", false)
    };
    let jab = ActionData {
        keys: ActionKeys {
            channel: None,
            ..jab.keys
        },
        ..jab
    };
    let strike = "fn on_resolve(ctx, caster, target) { ctx.damage(target, \"true\", 5); }";
    let jab = Abilities::load(&mut game, "jab", &jab, strike);

    // The channeler, of the lower id, holds Drain and Chant; an enemy beside it holds Jab, and
    // both channels aim at a third unit, the channeler's enemy.
    let slot = |action| (action, SlotKind::new(0), Rank::new(1));
    let slots = TimedSlots::new(ActionSlots::new([slot(drain), slot(chant)]));
    let channeler = Spawn::named(&game, "caster", Vec3::ZERO)
        .parts((Owner::new(PlayerSlot::new(0)), slots))
        .place(&mut game);
    let jabber = Spawn::named(&game, "caster", (1, 0, 0))
        .team(Team::new(1))
        .parts(Abilities::caster_parts(jab, 1))
        .place(&mut game);
    let struck = Spawn::named(&game, "combatant", (0, 0, 1))
        .team(Team::new(1))
        .place(&mut game);
    assert!(channeler < jabber);
    Abilities::cast(&mut game, channeler, ActionTarget::Unit(struck));
    game.step();
    let underway = game.part::<ActionProgress>(channeler).in_progress();
    assert!(matches!(underway, Some(InProgress::Channel { aim, .. }) if aim.slot == 0));

    // In one tick the channeler is ordered Chant, which cuts Drain, and the jabber Jab at it.
    // Chant resolves at once and channels; Drain's `on_interrupt` runs in that tick's step of
    // the channels, and Jab's damage, in the tick's Resolve, cuts Chant, whose `on_interrupt`
    // runs in the next tick's: neither cut is lost to the other.
    for (unit, slot, target) in [(channeler, 1, struck), (jabber, 0, channeler)] {
        ProgressDues::change_unit(&mut game, unit, |progress, dues| {
            progress.order(slot, ActionTarget::Unit(target), dues);
        });
    }
    let healths = |game: &Match| [channeler, struck].map(|unit| Stats::health(game, unit));
    assert_eq!(healths(&game), [500, 500]);
    game.step();
    assert_eq!(healths(&game), [495, 493]);
    assert_eq!(game.part::<ActionProgress>(channeler).in_progress(), None);
    game.step();
    assert_eq!(healths(&game), [495, 490]);
    assert_eq!(Abilities::failed_calls(&mut game), []);
}

#[test]
fn a_cast_keeps_the_rank_it_started_with_through_a_rank_learned_in_its_windup() {
    // Surge winds up 300 ms, 9 ticks, costs 50 mana at rank 1 and 80 at rank 2, cools down 10 s
    // and 6 s, and deals its rank's `damage`, 10 and 40. Cast at rank 1 in tick 0 by a caster of
    // 60 mana, its slot learns rank 2 in the windup: it resolves in tick 9 as the rank 1 it
    // started, paying 50, dealing 10 and ready 10 s, 300 ticks, later; where the slot's rank at
    // the resolve would cost 80, past the caster's 60, and stop the cast unpaid.
    let targeting = || Targeting::Unit(vec![FilterData::parse("enemies").unwrap()]);
    let ranked = |values: [i64; 2]| Ranked::PerRank(values.map(int).to_vec());
    let surge = ActionData {
        keys: ActionKeys {
            script: Some(PackagePath::parse("surge.rhai").unwrap()),
            range: Some(Ranked::One(RangeField::Range(ActionRange::meters(
                Num::int(5),
            )))),
            windup_ms: Some(Ranked::One(int(300))),
            cooldown_ms: Some(ranked([10_000, 6000])),
            cost: BTreeMap::from([(DeclaredName::new("mana").unwrap(), ranked([50, 80]))]),
            params: BTreeMap::from([(
                DeclaredName::new("damage").unwrap(),
                Param::Ranked(Ranked::PerRank(vec![Scalar::Int(10), Scalar::Int(40)])),
            )]),
            ..ActionData::of(targeting(), CastData::default()).keys
        },
        ..ActionData::of(targeting(), CastData::default())
    };
    let mut game = abilities_match();
    Abilities::load_stats(&mut game);
    let script = Units::compile_hooked(&mut game, STRIKE).unwrap();
    let surge = Actions::load(
        &mut game,
        PackageIndex::MODE,
        "surge",
        &surge,
        Some(script),
        2,
    )
    .unwrap();
    let caster = Abilities::caster(&mut game, surge, 1);
    game.part_mut::<Pools>(caster).take(MANA, Num::int(40));
    let target = Spawn::named(&game, "combatant", (1, 0, 0))
        .team(Team::new(1))
        .place(&mut game);
    Abilities::cast(&mut game, caster, ActionTarget::Unit(target));
    game.part_mut::<ActionSlots>(caster).learn(0);
    let read = |game: &Match| {
        let time = game.part::<SlotTimes>(caster).slot(0).unwrap();
        (
            Abilities::pool(game, caster),
            Stats::health(game, target),
            time.ready_at,
        )
    };
    game.run_until(9);
    assert_eq!(read(&game), (60, 500, Tick::ZERO));
    game.step();
    assert_eq!(read(&game), (10, 490, Tick::new(309)));
    assert_eq!(game.part::<ActionProgress>(caster).in_progress(), None);
    assert_eq!(Abilities::failed_calls(&mut game), []);
    // Its next cast is of the rank its slot holds now, once it is ready and can pay.
    assert_eq!(Abilities::slot(&game, caster).rank, Rank::new(2));
}

#[test]
fn a_charged_cast_resolves_at_its_release_or_full_with_its_share_and_its_origin() {
    // Draw: charges up to 3000 ms, 90 ticks, for 10 mana at its release. It deals its target its
    // share times 90, and ten times how far the caster stands from where it started.
    let script = r#"
fn on_resolve(ctx, caster, target) {
    ctx.damage(target, "true", ctx.charged * 90 + ctx.origin.distance_to(caster.position) * 10);
}
"#;
    let mut game = abilities_match();
    Abilities::load_stats(&mut game);
    let draw = || ActionData {
        keys: ActionKeys {
            script: Some(PackagePath::parse("draw.rhai").unwrap()),
            range: Some(Ranked::One(RangeField::Range(ActionRange::meters(
                Num::int(5),
            )))),
            charging: Some(ChargeUpData {
                max_ms: Ranked::One(int(3000)),
            }),
            cost: cost("mana", int(10)),
            ..ActionData::of(
                Targeting::Unit(vec![FilterData::parse("enemies").unwrap()]),
                CastData::default(),
            )
            .keys
        },
        ..ActionData::of(
            Targeting::Unit(vec![FilterData::parse("enemies").unwrap()]),
            CastData::default(),
        )
    };
    let plain = ActionData {
        keys: ActionKeys {
            charging: None,
            ..draw().keys
        },
        ..draw()
    };
    let draw = Abilities::load(&mut game, "draw", &draw(), script);
    let plain = Abilities::load(&mut game, "plain", &plain, script);
    let other = Abilities::load(&mut game, "other", &lash_out(), LASH_OUT);
    let caster = |game: &mut Match, x: i16| {
        let position = Vec3::from((x, 0, 0));
        let slots = TimedSlots::new(ActionSlots::new([
            (draw, SlotKind::new(0), Rank::new(1)),
            (other, SlotKind::new(0), Rank::new(1)),
        ]));
        let caster = Spawn::named(game, "caster", position)
            .team(Team::new(0))
            .parts((Owner::new(PlayerSlot::new(0)), slots))
            .place(game);
        let target = Spawn::named(game, "combatant", (x + 3, 0, 0))
            .team(Team::new(1))
            .place(game);
        (caster, target)
    };
    let order = |game: &mut Match, id: StableId, slot: u8, target: ActionTarget| {
        ProgressDues::change_unit(game, id, |progress, dues| {
            progress.order(slot, target, dues);
        });
    };
    let run_to = |game: &mut Match, tick: u64| game.run_until(tick);
    let share = |held: i64| Num::int(held) / Num::int(90);

    // Ordered in tick 0, it charges; in tick 10 the caster moves 2 m, which keeps the charge; its
    // order again in tick 30 releases it: 30 of 90 ticks, a third, as 24 fraction bits round it.
    let (released, target) = caster(&mut game, 0);
    order(&mut game, released, 0, ActionTarget::Unit(target));
    run_to(&mut game, 10);
    *game.part_mut::<Position>(released) = Position::from((-2, 0, 0));
    run_to(&mut game, 30);
    order(&mut game, released, 0, ActionTarget::Unit(target));
    game.step();
    let dealt = share(30) * Num::int(90) + Num::int(20);
    assert_eq!(game.part::<Life>(target).current(), Num::int(500) - dealt);
    assert_eq!(Abilities::pool(&game, released), 90);
    // Never released, it resolves full in tick 90 of its start: all 90.
    let start = game.now().get();
    let (full, target) = caster(&mut game, 20);
    order(&mut game, full, 0, ActionTarget::Unit(target));
    run_to(&mut game, start + 91);
    assert_eq!(game.part::<Life>(target).current(), Num::int(410));
    // Another action's order cancels it, and so does a stun: the draw spends nothing. Lash Out,
    // ordered instead, hits the target 3 m away for its 75 and costs its 35.
    for (cut, life, mana) in [(0_i16, 425, 65), (1, 500, 100)] {
        let (cancelled, target) = caster(&mut game, 40 + 20 * cut);
        order(&mut game, cancelled, 0, ActionTarget::Unit(target));
        game.step();
        if cut == 0 {
            order(&mut game, cancelled, 1, ActionTarget::None);
        } else {
            Units::set_blocks(&mut game, cancelled, &[Block::Cast]);
        }
        game.step();
        let now = game.now().get();
        run_to(&mut game, now + 100);
        assert_eq!(Stats::health(&game, target), life, "cut {cut}");
        assert_eq!(Abilities::pool(&game, cancelled), mana, "cut {cut}");
    }
    assert_eq!(Abilities::failed_calls(&mut game), []);
    // The same script in an action that does not charge fails its call.
    let position = Vec3::from((100, 0, 0));
    let slots = TimedSlots::new(ActionSlots::new([(plain, SlotKind::new(0), Rank::new(1))]));
    let caster = Spawn::named(&game, "caster", position)
        .team(Team::new(0))
        .parts((Owner::new(PlayerSlot::new(0)), slots))
        .place(&mut game);
    let target = Spawn::named(&game, "combatant", (103, 0, 0))
        .team(Team::new(1))
        .place(&mut game);
    Abilities::cast(&mut game, caster, ActionTarget::Unit(target));
    let failed = Abilities::failed_calls(&mut game);
    assert_eq!(failed.len(), 1);
    assert_eq!(
        failed[0].kind,
        FailureKind::Api(AbilitiesRefusal::NotCharged.refused())
    );

    // A restored start holds a charge, from 0 to 1, exactly when its action charges at its rank,
    // as `ctx.charge` reads one.
    let entity = game.unit_entity(caster);
    let checked = |action, charge| {
        let slots = ActionSlots::new([(action, SlotKind::new(0), Rank::new(1))]);
        let mut progress = ActionProgress::default();
        let mut loose = LooseDues::default();
        progress.order(0, ActionTarget::Unit(target), &mut loose.dues());
        let start = ActionStart {
            origin: Vec3::ZERO,
            charge,
        };
        let target = ActionTarget::Unit(target);
        let started = StartedOrder {
            resolves_at: Tick::new(5),
            start,
            rank: Rank::FIRST,
        };
        progress.schedule(target, started, &mut loose.dues());
        slots.check(&game, entity) && progress.check_against(&slots, &game)
    };
    let past = [Num::ONE + Num::EPSILON, Num::ZERO - Num::EPSILON];
    assert_eq!(
        [Num::ZERO, Num::ONE].map(|charge| checked(draw, Some(charge))),
        [true; 2]
    );
    assert!(checked(plain, None));
    assert!(!checked(draw, None));
    assert!(!checked(plain, Some(Num::ZERO)));
    assert_eq!(past.map(|charge| checked(draw, Some(charge))), [false; 2]);
}

#[test]
fn a_cast_reads_its_range_at_its_rank() {
    // 10 damage a meter of range; 1 for a global range, which reads as `()`.
    let script = r#"
fn on_resolve(ctx, caster, target) {
    if ctx.range == () {
        ctx.damage(target, "true", 1);
    } else {
        ctx.damage(target, "true", ctx.range * 10);
    }
}
"#;
    let mut game = abilities_match();
    Abilities::load_stats(&mut game);
    let near = Abilities::load(&mut game, "strike", &Abilities::strike(), script);
    let global = ActionData {
        keys: ActionKeys {
            range: Some(Ranked::One(RangeField::Range(ActionRange::Global))),
            ..Abilities::strike().keys
        },
        ..Abilities::strike()
    };
    let far = Abilities::load(&mut game, "far", &global, script);
    for (action, damage) in [(near, 50), (far, 1)] {
        let caster = Abilities::caster(&mut game, action, 1);
        let target = Spawn::named(&game, "combatant", (3, 0, 0))
            .team(Team::new(1))
            .place(&mut game);
        Abilities::cast(&mut game, caster, ActionTarget::Unit(target));
        assert_eq!(Stats::health(&game, target), 500 - damage);
    }
    assert_eq!(Abilities::failed_calls(&mut game), []);
}

#[test]
fn each_caster_draws_from_its_own_sequence() {
    // Each caster's Lash Out strikes the enemy beside it for two draws: tens, then ones.
    let script = r#"
fn on_resolve(ctx, caster, target) {
    let digits = [1, 2, 3, 4, 5, 6, 7, 8, 9];
    for unit in ctx.find(caster, caster.position, ctx.params.radius, "enemies") {
        ctx.damage(unit, "true", ctx.pick(digits) * 10 + ctx.pick(digits));
    }
}
"#;
    let mut game = abilities_match();
    Abilities::load_stats(&mut game);
    let action = Abilities::load(&mut game, "lash_out", &lash_out(), script);
    let first = Abilities::caster(&mut game, action, 1);
    let second = Spawn::named(&game, "caster", (20, 0, 0))
        .team(Team::new(0))
        .parts((
            Owner::new(PlayerSlot::new(0)),
            TimedSlots::new(ActionSlots::new([(action, SlotKind::new(0), Rank::new(1))])),
        ))
        .place(&mut game);
    let targets = [Num::int(1), Num::int(21)].map(|x| {
        Spawn::named(&game, "combatant", Vec3::from((x, 0, 0)))
            .team(Team::new(1))
            .place(&mut game)
    });
    Abilities::casts(
        &mut game,
        &[(first, ActionTarget::None), (second, ActionTarget::None)],
    );
    assert_eq!(Abilities::failed_calls(&mut game), []);
    // The sequence of `script.draw` for each caster in this tick, opened as the world opens it.
    let opener = game.resource::<SimRng>().opener();
    let sequence = |caster: StableId| opener.open(RngStream::new("script.draw"), caster);
    let damage = |mut rng: Rng| {
        let digits = NonZeroUsize::new(9).unwrap();
        let tens = i64::try_from(rng.pick(digits)).unwrap() + 1;
        let ones = i64::try_from(rng.pick(digits)).unwrap() + 1;
        tens * 10 + ones
    };
    let expected = [first, second].map(|caster| 500 - damage(sequence(caster)));
    assert_eq!(targets.map(|target| Stats::health(&game, target)), expected);
    // The two sequences are not one.
    let words = |caster| {
        let mut rng = sequence(caster);
        [rng.next_u64(), rng.next_u64()]
    };
    assert_ne!(words(first), words(second));
}

#[test]
fn a_cast_draws_from_its_casters_player_budget() {
    // Each player's budget holds one whole call: player 0's spinning cast spends all of its budget,
    // and player 1's strike in the same tick still resolves from its own, which it spends as it
    // does alone.
    let mut left = Vec::new();
    for spins in [true, false] {
        let limits = ScriptLimits::new(ScriptLimitsData {
            player: ScriptLimits::ROOMY.per_call().get(),
            ..ScriptLimits::ROOMY.into()
        })
        .unwrap();
        let declared = [Capability::Stats, Capability::Combat, Capability::Abilities];
        let mut game = Abilities::match_of(limits, &declared);
        let data = ActionData {
            keys: ActionKeys {
                params: BTreeMap::new(),
                ..lash_out().keys
            },
            ..lash_out()
        };
        let spin = Abilities::load(
            &mut game,
            "spin",
            &data,
            "fn on_resolve(ctx, caster, target) { loop {} }",
        );
        let strike = Abilities::load(&mut game, "strike", &Abilities::strike(), STRIKE);
        let spinner = Abilities::caster(&mut game, spin, 1);
        let striker = Spawn::named(&game, "caster", (0, 0, 1))
            .team(Team::new(0))
            .parts((
                Owner::new(PlayerSlot::new(1)),
                TimedSlots::new(ActionSlots::new([(strike, SlotKind::new(0), Rank::new(1))])),
            ))
            .place(&mut game);
        let enemy = Spawn::named(&game, "combatant", (1, 0, 0))
            .team(Team::new(1))
            .place(&mut game);
        let casts = [
            (spinner, ActionTarget::None),
            (striker, ActionTarget::Unit(enemy)),
        ];
        Abilities::casts(&mut game, if spins { &casts } else { &casts[1..] });
        let limited = FailedCall {
            id: Some(spinner),
            hook: Release::hook("on_resolve"),
            kind: FailureKind::CallLimit,
        };
        let expected: Vec<_> = spins.then_some(limited).into_iter().collect();
        assert_eq!(Abilities::failed_calls(&mut game), expected);
        // The strike's 50 true damage: 500 → 450, and its cost of 10: 100 → 90.
        assert_eq!(Stats::health(&game, enemy), 450);
        assert_eq!(Abilities::pool(&game, striker), 90);
        let mut budgets = game.resource_mut::<ScriptBudgets>();
        let spent = if spins {
            0
        } else {
            ScriptLimits::ROOMY.per_call().get()
        };
        assert_eq!(
            budgets.get_mut(BudgetOf::Player(PlayerSlot::new(0))).left(),
            spent
        );
        left.push(budgets.get_mut(BudgetOf::Player(PlayerSlot::new(1))).left());
    }
    assert_eq!(left[0], left[1]);
    assert!(left[0] < ScriptLimits::ROOMY.per_call().get());
}

#[test]
fn a_channel_with_no_end_pays_by_its_level_until_an_order_waits_out_its_wind_down() {
    // Hack, as Zero Hour's hacker: a windup of 1000 ms, 30 ticks at 30 a second, spread by half
    // each way; then a channel of no end that ticks each 100 ms, 3 ticks, and pays its owner 2
    // gold at level 1 on `valor` and 5 at level 2; an order that cuts it waits 200 ms, 6 ticks.
    let declared = [
        Capability::Stats,
        Capability::Combat,
        Capability::Abilities,
        Capability::Navigation,
        Capability::Orders,
        Capability::Progression,
    ];
    let mut game = Abilities::match_of(ScriptLimits::ROOMY, &declared);
    Navigation::load_paths(&mut game, Paths::default());
    let book = TrackBook::sample();
    book.clone().load_into(&mut game);
    TrackBook::share_names(&mut game);
    let cast = || ActionData::of(Targeting::None, CastData::default());
    let hack = ActionData {
        keys: ActionKeys {
            windup_ms: Some(Ranked::One(int(1000))),
            channel: Some(ChannelData {
                duration_ms: None,
                tick_ms: Ranked::One(int(100)),
                damage_interrupts: false,
                windup_spread: Some(Ranked::One(Number::Value(Scalar::Decimal(Num::HALF)))),
                wind_down_ms: Some(Ranked::One(int(200))),
                pays: Some(ChannelPaysData {
                    resource: DeclaredName::new("gold").unwrap(),
                    track: Some(DeclaredName::new("valor").unwrap()),
                    amount: vec![2, 5],
                }),
            }),
            ..cast().keys
        },
        ..cast()
    };
    let hack = Actions::load(&mut game, PackageIndex::MODE, "hack", &hack, None, 1).unwrap();
    let gold = |game: &Match| {
        let resources = game.player_resources(PlayerSlot::new(0)).unwrap();
        resources.amount(ResourceId::new(0))
    };
    let after = |game: &mut Match, tick: u64| game.run_until(tick + 1);
    let underway = |game: &Match, id| game.part::<ActionProgress>(id).in_progress();
    let order = |game: &mut Match, directive| {
        game.step_orders(PlayerSlot::new(0), &[directive]);
    };
    let walk = |id, x, z| {
        let to = GroundPoint {
            x: Num::int(x),
            z: Num::int(z),
        };
        Order::one(id, OrdersDirective::Move { to })
    };
    // Cast at tick 0, its windup 30 × (1/2 + f) ticks, to whole ticks down, f the caster's draw
    // of `abilities.windup` in that tick: 30 × (1/2 + 9 234 716 / 2²⁴) = 31.51, so 31.
    let first = Spawn::named(&game, "walking caster", Vec3::ZERO)
        .parts(Abilities::caster_parts(hack, 1))
        .place(&mut game);
    Abilities::cast(&mut game, first, ActionTarget::None);
    let opener = game.resource::<SimRng>().opener();
    let fraction = opener
        .open(RngStream::new("abilities.windup"), first)
        .fraction();
    assert_eq!(fraction, Num::from_bits(9_234_716));
    let Some(InProgress::Order {
        phase: OrderPhase::Started(started),
        ..
    }) = underway(&game, first)
    else {
        panic!("Hack winds up");
    };
    assert_eq!(started.resolves_at, Tick::new(31));
    // It channels from tick 32 and pays 2 in ticks 35, 38 and 41.
    after(&mut game, 34);
    assert_eq!(gold(&game), 0);
    after(&mut game, 35);
    assert_eq!(gold(&game), 2);
    after(&mut game, 41);
    assert_eq!(gold(&game), 6);
    // A walk to z = 5 in tick 42 cuts it before its tick 44; it winds down to tick 48, where a
    // walk to x = 5, given in tick 45, replaced the first: the unit stands, paid no more, then
    // walks along x from tick 49, a meter a tick.
    order(&mut game, walk(first, 0, 5));
    let wind_down = InProgress::WindDown {
        slot: 0,
        until: Tick::new(48),
    };
    assert_eq!(underway(&game, first), Some(wind_down));
    after(&mut game, 44);
    order(&mut game, walk(first, 5, 0));
    // The walk it holds is due as the wind-down ends, by the index that gives held orders by
    // tick, then stable id, so two given in one tick go in the same order in every world.
    let entity = game.unit_entity(first);
    let holds = game.resource::<DueIndex<HeldOrder>>();
    assert_eq!(holds.due_at(entity), Some(Tick::new(48)));
    after(&mut game, 48);
    assert_eq!(underway(&game, first), None);
    assert_eq!(game.part::<Position>(first).get(), Vec3::ZERO);
    assert_eq!(gold(&game), 6);
    after(&mut game, 50);
    assert_eq!(game.part::<Position>(first).get(), Vec3::from((2, 0, 0)));

    // At level 2 on `valor`, 50 into it, a caster pays 5 a tick. A stop in its wind-down ends it
    // at once and drops the walk it holds, so the unit stands; a death in its channel ends it at
    // once too, with no wind-down: neither pays again.
    let channel = |game: &mut Match, x: i16| {
        let id = Spawn::named(game, "walking caster", Vec3::ZERO)
            .parts(Abilities::caster_parts(hack, 1))
            .place(game);
        *game.part_mut::<Position>(id) = Position::from((x, 0, 0));
        let mut experience = Experience::new(TrackSet::from([TrackId::new(1)]));
        experience.add(
            TrackId::new(1),
            Num::int(50),
            book.thresholds(TrackId::new(1)),
        );
        game.insert_parts(id, experience);
        Abilities::cast(game, id, ActionTarget::None);
        let Some(InProgress::Order {
            phase: OrderPhase::Started(started),
            ..
        }) = underway(game, id)
        else {
            panic!("Hack winds up");
        };
        let paid = started.resolves_at.get() + 4;
        let held = gold(game);
        after(game, paid);
        assert_eq!(gold(game), held + 5);
        id
    };
    let stopped = channel(&mut game, 20);
    order(&mut game, walk(stopped, 20, 5));
    assert!(matches!(
        underway(&game, stopped),
        Some(InProgress::WindDown { .. })
    ));
    order(&mut game, Order::one(stopped, OrdersDirective::Stop));
    assert_eq!(underway(&game, stopped), None);
    assert_eq!(game.part::<HeldOrder>(stopped).get(), None);
    let killed = channel(&mut game, 40);
    Combat::queue_damage(&mut game, None, killed, Num::int(1000), "true");
    game.step();
    assert_eq!(underway(&game, killed), None);
    let held = gold(&game);
    let later = game.now().get() + 9;
    game.run_until(later);
    assert_eq!(gold(&game), held);
    assert_eq!(game.part::<Position>(stopped).get(), Vec3::from((20, 0, 0)));
    assert_eq!(Abilities::failed_calls(&mut game), []);
}

#[test]
fn a_reset_held_through_a_wind_down_marks_its_unit_as_it_is_given() {
    // A chant channels with no end, and an order that cuts it waits 100 ms, 3 ticks. Its unit,
    // of stable id 0, thinks every 250 ms, 8 ticks, in ticks 0, 8 and so on, and resets when
    // more than a meter from where it spawned, the origin.
    let declared = [
        Capability::Stats,
        Capability::Combat,
        Capability::Abilities,
        Capability::Navigation,
        Capability::Orders,
    ];
    let mut game = Abilities::match_of(ScriptLimits::ROOMY, &declared);
    Navigation::load_paths(&mut game, Paths::default());
    let cast = || ActionData::of(Targeting::None, CastData::default());
    let chant = ActionData {
        keys: ActionKeys {
            channel: Some(ChannelData {
                duration_ms: None,
                tick_ms: Ranked::One(int(100)),
                damage_interrupts: false,
                windup_spread: None,
                wind_down_ms: Some(Ranked::One(int(100))),
                pays: None,
            }),
            ..cast().keys
        },
        ..cast()
    };
    let chant = Actions::load(&mut game, PackageIndex::MODE, "chant", &chant, None, 1).unwrap();
    let ai = "fn on_think(ctx, unit) {
        if unit.position.distance_to(unit.spawn_position) > unit.params.leash { ctx.order_reset(); }
    }";
    let leash = [("leash", Scalar::Decimal(Num::ONE))];
    let chanter = Orders::ai_type(&mut game, &[], &leash, Some(ai));
    Abilities::give_caster(&mut game, chanter, 100, 20);
    Units::give_type(&mut game, chanter, MoveStep::new(Num::ONE).unwrap());
    let unit = Spawn::of(chanter, Vec3::ZERO)
        .parts(Abilities::caster_parts(chant, 1))
        .place(&mut game);
    assert_eq!(unit.get(), 0);
    let entity = game.unit_entity(unit);
    let mut life = game.entity_mut(entity);
    life.get_mut::<Life>().unwrap().take(Num::int(60));
    Abilities::cast(&mut game, unit, ActionTarget::None);
    // After each tick: what is under way, the order it holds, whether it resets, where it
    // stands, and its health.
    let state = |game: &Match| {
        (
            game.part::<ActionProgress>(unit).in_progress(),
            game.part::<HeldOrder>(unit).get(),
            game.try_part::<Resetting>(unit).is_some(),
            game.part::<Position>(unit).get().x,
            Stats::health(game, unit),
        )
    };
    let after = |game: &mut Match, tick: u64| game.run_until(tick + 1);
    let x = Num::int;

    // Put 5 m out before its think of tick 8, it orders its reset there, which cuts the chant:
    // the unit winds down to tick 11 and holds the reset, and no reset is under way yet.
    after(&mut game, 6);
    *game.part_mut::<Position>(unit) = Position::from((5, 0, 0));
    let wind_down = Some(InProgress::WindDown {
        slot: 0,
        until: Tick::new(11),
    });
    let held = Some(UnitOrder::Reset);
    for tick in 8..11 {
        after(&mut game, tick);
        assert_eq!(state(&game), (wind_down, held, false, x(5), 440));
    }
    after(&mut game, 11);
    assert_eq!(state(&game), (None, held, false, x(5), 440));
    // Tick 12 gives the reset, as its wind-down ended: the unit resets from there, so the move
    // its player orders in that tick finds no unit, and it walks home a meter a tick.
    let away = GroundPoint {
        x: Num::int(5),
        z: Num::int(9),
    };
    let walk = Order::one(unit, OrdersDirective::Move { to: away });
    game.step_orders(PlayerSlot::new(0), &[walk]);
    assert_eq!(state(&game), (None, None, true, x(4), 440));
    let dropped = game.resource::<DroppedOrders<OrderDropCause>>();
    let drops: Vec<_> = dropped.iter().map(|drop| (drop.unit, drop.cause)).collect();
    assert_eq!(drops, [(None, OrderDropCause::NoUnit)]);
    // Home after tick 16, its reset ends as tick 17 thinks, its pools full.
    after(&mut game, 16);
    assert_eq!(state(&game), (None, None, true, x(0), 440));
    after(&mut game, 17);
    assert_eq!(state(&game), (None, None, false, x(0), 500));
}

#[test]
fn a_starting_cooldown_runs_from_its_units_start_and_a_waiting_one_stands_still_while_blocked() {
    // Power: a cast of a cooldown of 1000 ms, 30 ticks, that starts cooling and waits while
    // blocked; Plain the same of neither. A caster of both comes in tick 0: its start puts Power
    // on cooldown to tick 30, and leaves Plain ready.
    let mut game = Abilities::match_of(ScriptLimits::ROOMY, &[Capability::Abilities]);
    let data = |cools: bool| {
        let cast = ActionData::of(Targeting::None, CastData::default());
        ActionData {
            keys: ActionKeys {
                script: Some(PackagePath::parse("cast.rhai").unwrap()),
                cooldown_ms: Some(Ranked::One(int(1000))),
                starts_cooling: cools,
                cooldown_waits: cools,
                ..cast.keys
            },
            ..cast
        }
    };
    let idle = "fn on_resolve(ctx, caster, target) {}";
    let power = Abilities::load(&mut game, "power", &data(true), idle);
    let plain = Abilities::load(&mut game, "plain", &data(false), idle);
    let book = game.resource::<ActionBook>().clone();
    let slots =
        ActionSlots::new([power, plain].map(|action| (action, SlotKind::new(0), Rank::new(1))));
    let caster = Spawn::named(&game, "caster", Vec3::ZERO)
        .parts((
            Owner::new(PlayerSlot::new(0)),
            TimedSlots::spawned(slots, &book, Tick::ZERO),
        ))
        .place(&mut game);
    let time = |game: &Match, slot| game.part::<SlotTimes>(caster).slot(slot).unwrap();
    assert_eq!(time(&game, 0).ready_at, Tick::new(30));
    assert_eq!(time(&game, 1).ready_at, Tick::ZERO);
    // Blocked from casting in ticks 10 to 19, Power waits from tick 10: in tick 15 it is ready by
    // tick 35, and as the block ends in tick 20 its ready tick moves back by the 10 ticks it
    // waited, to 40; Plain, ready, waits for nothing.
    game.run_until(10);
    Units::set_blocks(&mut game, caster, &[Block::Cast]);
    game.step();
    assert_eq!(time(&game, 0).waits_from, Some(Tick::new(10)));
    assert_eq!(time(&game, 1).waits_from, None);
    game.run_until(15);
    assert_eq!(time(&game, 0).ready_by(Tick::new(15)), Tick::new(35));
    game.run_until(20);
    Units::set_blocks(&mut game, caster, &[]);
    game.step();
    assert_eq!(time(&game, 0).ready_at, Tick::new(40));
    assert_eq!(time(&game, 0).waits_from, None);
    // A cast of it in tick 39 fails; in tick 40 it goes, to tick 70.
    game.run_until(39);
    let cast = |game: &mut Match| {
        ProgressDues::change_unit(game, caster, |progress, dues| {
            progress.order(0, ActionTarget::None, dues);
        });
        game.step();
    };
    cast(&mut game);
    assert_eq!(time(&game, 0).ready_at, Tick::new(40));
    cast(&mut game);
    assert_eq!(time(&game, 0).ready_at, Tick::new(70));
    assert_eq!(Abilities::failed_calls(&mut game), []);
}

#[test]
fn a_public_cooldown_lists_on_its_owners_timers_once_its_unit_is_no_site_and_lives_and_leaves_as_it_goes()
 {
    // Power: a public cast of a cooldown of 30 ticks that starts cooling; Plain, beside it, is
    // not public. Player 0's caster spawns whole in tick 0, and its second as a site.
    let mut game = Abilities::match_of(ScriptLimits::ROOMY, &[Capability::Abilities]);
    let data = |public: bool| {
        let cast = ActionData::of(Targeting::None, CastData::default());
        ActionData {
            keys: ActionKeys {
                script: Some(PackagePath::parse("cast.rhai").unwrap()),
                cooldown_ms: Some(Ranked::One(int(1000))),
                starts_cooling: true,
                public,
                ..cast.keys
            },
            ..cast
        }
    };
    let idle = "fn on_resolve(ctx, caster, target) {}";
    let plain = Abilities::load(&mut game, "plain", &data(false), idle);
    let power = Abilities::load(&mut game, "power", &data(true), idle);
    let players = [0, 1].map(|slot| game.player_entity(PlayerSlot::new(slot)).unwrap());
    for player in players {
        game.entity_mut(player).insert(PublicTimers::default());
    }
    let book = game.resource::<ActionBook>().clone();
    let spawn = |game: &mut Match, x: i16| {
        let slots = [plain, power].map(|action| (action, SlotKind::new(0), Rank::new(1)));
        let slots = TimedSlots::spawned(ActionSlots::new(slots), &book, Tick::ZERO);
        Spawn::named(game, "caster", (x, 0, 0))
            .parts((Owner::new(PlayerSlot::new(0)), slots))
            .place(game)
    };
    let first = spawn(&mut game, 0);
    let site = spawn(&mut game, 5);
    game.insert_parts(site, Unfinished);
    let timers = |game: &Match| {
        players.map(|player| {
            let timers = game.get::<PublicTimers>(player).unwrap();
            timers
                .iter()
                .map(|timer| (timer.unit, timer.slot))
                .collect::<Vec<_>>()
        })
    };
    game.step();
    assert_eq!(timers(&game), [vec![(first, 1)], vec![]]);
    let listed = *game
        .get::<PublicTimers>(players[0])
        .unwrap()
        .iter()
        .next()
        .unwrap();
    let ready = SlotTime {
        ready_at: Tick::new(30),
        charges: None,
        toggle: false,
        waits_from: None,
    };
    let expected = PublicTimer {
        unit: first,
        slot: 1,
        action: power,
        time: ready,
    };
    assert_eq!(listed, expected);
    // The site completes: listed after the first, by its id. The first goes to player 1.
    let entity = game.unit_entity(site);
    game.entity_mut(entity).remove::<Unfinished>();
    game.step();
    assert_eq!(timers(&game), [vec![(first, 1), (site, 1)], vec![]]);
    game.insert_parts(first, Owner::new(PlayerSlot::new(1)));
    game.step();
    assert_eq!(timers(&game), [vec![(site, 1)], vec![(first, 1)]]);
    // A unit that loses its owner leaves its timers, and so do a dead one, until it lives
    // again, and one removed.
    let entity = game.unit_entity(site);
    let team = *game.get::<Team>(entity).unwrap();
    game.change_side(entity, None, team);
    game.step();
    assert_eq!(timers(&game), [vec![], vec![(first, 1)]]);
    let entity = game.unit_entity(first);
    game.insert_parts(first, Dead);
    game.step();
    assert_eq!(timers(&game), [vec![], vec![]]);
    game.entity_mut(entity).remove::<Dead>();
    game.step();
    assert_eq!(timers(&game), [vec![], vec![(first, 1)]]);
    game.remove_units(&[entity]);
    game.step();
    assert_eq!(timers(&game), [vec![], vec![]]);
}

#[test]
fn a_cooldown_its_player_keeps_is_shared_by_its_units_through_a_restore_a_cut_and_a_toggle() {
    // Power: a public cooldown of 1000 ms, 30 ticks, its player's, at 10 mana a cast. Player 0's two
    // casters share it, and player 1's caster has its own: in tick 0 the first of player 0 casts,
    // in tick 1 its second may not and player 1's may, and in tick 30 player 0's second may, as a
    // bot's start checks find it too.
    let mut game = Abilities::match_of(
        ScriptLimits::ROOMY,
        &[Capability::Stats, Capability::Abilities],
    );
    Abilities::load_stats(&mut game);
    let power = ActionData {
        keys: ActionKeys {
            script: Some(PackagePath::parse("cast.rhai").unwrap()),
            cooldown_ms: Some(Ranked::One(int(1000))),
            cost: cost("mana", int(10)),
            cooldown_holder: CooldownHolder::Player,
            public: true,
            ..ActionData::of(Targeting::None, CastData::default()).keys
        },
        ..ActionData::of(Targeting::None, CastData::default())
    };
    let twin = ActionData {
        keys: ActionKeys {
            script: Some(PackagePath::parse("cast.rhai").unwrap()),
            cooldown_ms: Some(Ranked::One(int(1000))),
            cost: cost("mana", int(10)),
            cooldown_holder: CooldownHolder::Player,
            cooldown_of: Some(DeclaredName::new("power").unwrap()),
            ..ActionData::of(Targeting::None, CastData::default()).keys
        },
        ..ActionData::of(Targeting::None, CastData::default())
    };
    let power = Abilities::load(
        &mut game,
        "power",
        &power,
        "fn on_resolve(ctx, caster, target) {}",
    );
    // Twin keeps its player's cooldown under Power's, one cooldown for both.
    let twin = Abilities::load(
        &mut game,
        "twin",
        &twin,
        "fn on_resolve(ctx, caster, target) {}",
    );
    // Trim takes 500 ms, 15 ticks, off its caster's Power; Aura is a toggle at no cost, its
    // cooldown of 1000 ms its player's too.
    let plain = ActionData {
        keys: ActionKeys {
            script: Some(PackagePath::parse("cast.rhai").unwrap()),
            ..ActionData::of(Targeting::None, CastData::default()).keys
        },
        ..ActionData::of(Targeting::None, CastData::default())
    };
    let trim = r#"fn on_resolve(ctx, caster, target) { ctx.cut_cooldown(caster, "power", 500); }"#;
    let trim = Abilities::load(&mut game, "trim", &plain, trim);
    let aura = ActionData {
        keys: ActionKeys {
            toggle: Some(Toggle::CostPerSecond(BTreeMap::new())),
            cooldown_ms: Some(Ranked::One(int(1000))),
            cooldown_holder: CooldownHolder::Player,
            ..plain.keys
        },
        ..plain
    };
    let idle = "fn on_resolve(ctx, caster, target) {}";
    let aura = Abilities::load(&mut game, "aura", &aura, idle);
    // Flare is a cast at a point, Bolt one at a unit, which a start's check takes no point for.
    let at = |targeting| ActionData {
        keys: ActionKeys {
            script: Some(PackagePath::parse("cast.rhai").unwrap()),
            ..ActionData::of(targeting, CastData::default()).keys
        },
        ..ActionData::of(Targeting::None, CastData::default())
    };
    let flare = Abilities::load(&mut game, "flare", &at(Targeting::Point), idle);
    let all = vec![FilterData::parse("all").unwrap()];
    let bolt = Abilities::load(&mut game, "bolt", &at(Targeting::Unit(all)), idle);
    for player_slot in [0, 1] {
        let player = game.player_entity(PlayerSlot::new(player_slot)).unwrap();
        game.entity_mut(player)
            .insert((PlayerCooldowns::default(), PublicTimers::default()));
    }
    let caster = |game: &mut Match, player_slot, x| {
        Spawn::named(game, "caster", (x, 0, 0))
            .parts((
                Owner::new(PlayerSlot::new(player_slot)),
                TimedSlots::new(ActionSlots::new(
                    [power, trim, aura, twin, flare, bolt]
                        .map(|action| (action, SlotKind::new(0), Rank::new(1))),
                )),
            ))
            .place(game)
    };
    let [first, second, other] =
        [(0, 0), (0, 5), (1, 10)].map(|(slot, x)| caster(&mut game, slot, x));
    let mana = |game: &Match| [first, second, other].map(|id| Abilities::pool(game, id));
    Abilities::cast(&mut game, first, ActionTarget::None);
    assert_eq!(mana(&game), [90, 100, 100]);
    let held = |game: &Match| {
        let player = game.player_entity(PlayerSlot::new(0)).unwrap();
        game.get::<PlayerCooldowns>(player).unwrap().clone()
    };
    assert_eq!(held(&game).ready_at(power), Tick::new(30));
    // In tick 1 the second may start neither Power nor Twin, which its player keeps under Power,
    // and player 1's may; Flare starts, and Bolt, at a unit, is ready but for its target.
    let may_start = |game: &mut Match, unit, slots: &[u8]| {
        let now = game.resource::<SimTick>().end();
        let mut checks = SystemState::<StartChecks<'_, '_>>::new(game);
        let checks = checks.get(game).unwrap();
        slots
            .iter()
            .map(|&slot| checks.may_start(unit, slot, now))
            .collect::<Vec<_>>()
    };
    let afforded = Some(StartCost::Afforded);
    assert_eq!(
        may_start(&mut game, second, &[0, 3, 4, 5]),
        [None, None, afforded, afforded]
    );
    assert_eq!(may_start(&mut game, other, &[0, 3]), [afforded; 2]);
    Abilities::casts(
        &mut game,
        &[(second, ActionTarget::None), (other, ActionTarget::None)],
    );
    assert_eq!(mana(&game), [90, 100, 90]);
    game.run_until(30);
    assert_eq!(may_start(&mut game, second, &[0, 3]), [afforded; 2]);
    Abilities::cast(&mut game, second, ActionTarget::None);
    assert_eq!(mana(&game), [90, 90, 90]);
    // A save and a restore keep the player's cooldown, now to tick 60.
    let kept = held(&game);
    assert_eq!(kept.ready_at(power), Tick::new(60));
    let mut snapshot = Vec::new();
    game.snapshot(&mut snapshot);
    let player = game.player_entity(PlayerSlot::new(0)).unwrap();
    game.entity_mut(player).insert(PlayerCooldowns::default());
    game.restore_in_place(&snapshot).unwrap();
    assert_eq!(held(&game), kept);
    // Tick 31: the first's Trim cuts 15 ticks off the 29 left of the player's Power, which the
    // second's cast started, to tick 45: in tick 44 the first may not cast it, in tick 45 it does.
    let order = |game: &mut Match, unit, slot| {
        ProgressDues::change_unit(game, unit, |progress, dues| {
            progress.order(slot, ActionTarget::None, dues);
        });
        game.step();
    };
    assert_eq!(game.now(), Tick::new(31));
    order(&mut game, first, 1);
    assert_eq!(held(&game).ready_at(power), Tick::new(45));
    // Each unit's public slot of Power lists its player's ready tick, as its player's timers took
    // them at tick 31's start, before the cut: 60 for player 0's, 31 for player 1's, whose caster
    // cast in tick 1. By tick 44 the second's, which did nothing since, takes the cut's 45 too.
    let public = |game: &Match, player_slot| {
        let player = game.player_entity(PlayerSlot::new(player_slot)).unwrap();
        let timers = game.get::<PublicTimers>(player).unwrap().iter();
        let timers = timers.map(|timer| (timer.unit, timer.slot, timer.time.ready_at.get()));
        timers.collect::<Vec<_>>()
    };
    assert_eq!(
        [public(&game, 0), public(&game, 1)],
        [vec![(first, 0, 60), (second, 0, 60)], vec![(other, 0, 31)]]
    );
    game.run_until(44);
    assert_eq!(public(&game, 0), [(first, 0, 45), (second, 0, 45)]);
    Abilities::cast(&mut game, first, ActionTarget::None);
    assert_eq!(mana(&game), [90, 90, 90]);
    Abilities::cast(&mut game, first, ActionTarget::None);
    assert_eq!(mana(&game), [80, 90, 90]);
    assert_eq!(held(&game).ready_at(power), Tick::new(75));
    // Tick 46: the first turns Aura on, which cools down to tick 76 for its player. Turned off
    // in tick 76, it cools down again, to tick 106, for the player too: the second may not turn
    // it on in tick 77, and does in tick 106.
    let aura_on = |game: &Match, unit| game.part::<SlotTimes>(unit).slot(2).unwrap().toggle;
    order(&mut game, first, 2);
    assert!(aura_on(&game, first));
    assert_eq!(held(&game).ready_at(aura), Tick::new(76));
    game.run_until(76);
    order(&mut game, first, 2);
    assert!(!aura_on(&game, first));
    assert_eq!(held(&game).ready_at(aura), Tick::new(106));
    order(&mut game, second, 2);
    assert!(!aura_on(&game, second));
    game.run_until(106);
    order(&mut game, second, 2);
    assert!(aura_on(&game, second));
    assert_eq!(held(&game).ready_at(aura), Tick::new(136));
    // Tick 107: the second's Twin casts for 10 mana and cools Power to tick 137, under which its
    // player keeps Twin's: in tick 108 the first's Power may not cast, and Twin holds no
    // cooldown of its own.
    order(&mut game, second, 3);
    assert_eq!(mana(&game), [80, 80, 90]);
    assert_eq!(held(&game).ready_at(power), Tick::new(137));
    assert_eq!(held(&game).ready_at(twin), Tick::ZERO);
    Abilities::cast(&mut game, first, ActionTarget::None);
    assert_eq!(mana(&game), [80, 80, 90]);
    assert_eq!(Abilities::failed_calls(&mut game), []);
}

#[test]
fn a_toggle_drains_a_share_of_its_pool_each_tick_turns_off_below_its_floor_and_may_kill() {
    // Siphon drains a quarter of its caster's 100 mana a second, 25, and turns off below half of
    // it; Burn drains half of its caster's 500 life a second, 250, with no floor. At 30 ticks a
    // second, k ticks drain ⌈k × a second's bits / 30⌉ bits, a tick's share with its remainder
    // carried, from tick 1, the tick after the cast's: tick k is the k-th that drains.
    let mut game = Abilities::match_of(
        ScriptLimits::ROOMY,
        &[Capability::Stats, Capability::Combat, Capability::Abilities],
    );
    let share = |name: &str, share: &str, off_below: Option<&str>| {
        let number =
            |text: &str| Ranked::One(Number::Value(Scalar::Decimal(text.parse().unwrap())));
        let cost = SecondCost::Share(ShareCost {
            share: number(share),
            off_below: off_below.map(number),
        });
        ActionData {
            keys: ActionKeys {
                script: Some(PackagePath::parse("cast.rhai").unwrap()),
                toggle: Some(Toggle::CostPerSecond(BTreeMap::from([(
                    DeclaredName::new(name).unwrap(),
                    cost,
                )]))),
                ..ActionData::of(Targeting::None, CastData::default()).keys
            },
            ..ActionData::of(Targeting::None, CastData::default())
        }
    };
    let idle = "fn on_resolve(ctx, caster, target) {}";
    let siphon = Abilities::load(
        &mut game,
        "siphon",
        &share("mana", "0.25", Some("0.5")),
        idle,
    );
    let burn = Abilities::load(&mut game, "burn", &share("health", "0.5", None), idle);
    let siphoning = Abilities::caster(&mut game, siphon, 1);
    let burning = Abilities::caster(&mut game, burn, 1);
    Abilities::casts(
        &mut game,
        &[
            (siphoning, ActionTarget::None),
            (burning, ActionTarget::None),
        ],
    );
    let state = |game: &Match| {
        let on = |id| Abilities::time(game, id).toggle;
        let mana = game.part::<Pools>(siphoning).current(MANA).unwrap();
        let life = game.part::<Life>(burning).current();
        let dead = game.get::<Dead>(game.unit_entity(burning)).is_some();
        (on(siphoning), mana, on(burning), life, dead)
    };
    let bits = |whole: i64| whole << Num::FRAC_BITS;
    let drained = |per_second: i64, ticks: u64| {
        (ticks * bits(per_second).cast_unsigned())
            .div_ceil(30)
            .cast_signed()
    };
    // Tick 59: Burn has drained ⌈59 × 250 × 2²⁴ / 30⌉ of the 500.
    game.run_until(60);
    let life = Num::from_bits(bits(500) - drained(250, 59));
    let (_, _, on, left, dead) = state(&game);
    assert_eq!((on, left, dead), (true, life, false));
    // Tick 60: Siphon has drained 50, exactly half, which is not below it, and stays on; Burn
    // empties its caster's life, which kills it, and turns off.
    game.step();
    assert_eq!(state(&game), (true, Num::int(50), false, Num::ZERO, true));
    // Tick 61: Siphon drains below half, ⌈61 × 25 × 2²⁴ / 30⌉ of the 100, and turns off; off,
    // it drains no more.
    game.step();
    let mana = Num::from_bits(bits(100) - drained(25, 61));
    let (on, left, ..) = state(&game);
    assert_eq!((on, left), (false, mana));
    game.run_until(91);
    assert_eq!(state(&game).1, mana);
    assert_eq!(Abilities::failed_calls(&mut game), []);
}
