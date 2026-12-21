use std::collections::BTreeMap;
use std::num::NonZeroU8;

use bevy_ecs::world::Mut;
use campfire_abilities::internals::MANA;
use campfire_abilities::*;
use campfire_actions::{
    ActionData, ActionKeys, ActionPassiveData, ActionRange, ActionSlots, ActionTarget, Actions,
    Cooldowns, EffectTo, ListedEffect, RangeField, SlotCommit, SlotKind, SlotTimes, Targeting,
    TimedSlots,
};
use campfire_capabilities::internals::*;
use campfire_capabilities::{Match, Release};
use campfire_combat::{
    CombatBook, CombatRefusal, Damage, DamageCause, DamageEffectData, DamagePass, PassEntry,
    RecentAttack, RecentAttackers,
};
use campfire_common::{DeclaredName, PlayerSlot, StateHash, Tick, Ticks};
use campfire_declarations::ById;
use campfire_declarations::internals::BookLoad;
use campfire_math::{Num, Vec3};
use campfire_progression::{
    Experience, Progression, ProgressionRefusal, Thresholds, TrackData, TrackSet, XpEffectData,
    XpGives,
};
use campfire_projectiles::{
    ProjectileData, ProjectileDeliveryData, ProjectileFlightData, Projectiles, StraightData,
};
use campfire_script::internals::FailedCall;
use campfire_script::{ApiError, CapabilityRefusal, FailureKind, ScriptLimits};
use campfire_sim::internals::SimWorldInternals;
use campfire_sim::{Capability, EntityIndex, PredictionStarted, SimTick, SimWorld, Unpredicted};
use campfire_stats::{
    Applier, Hold, IntervalActionData, IntervalRevival, ModifierActions, ModifierBook,
    ModifierClocks, ModifierData, ModifierEffectData, Modifiers, Pools, PurgeEffectData,
    StartActionData, StatChange, StatOp, Stats,
};
use campfire_units::internals::Spawn;
use campfire_units::{Dead, Life, Owner, TagData, UnitTypeCore, Units};
use campfire_values::{
    Block, DamageKind, DeathKind, FilterData, ModifierId, Number, PackageIndex, PackagePath, Rank,
    Ranked, Stat, Team, TrackId, TypeScope, UnitTags,
};

use crate::abilities::{
    LASH_OUT, abilities_match, abilities_match_with_modifiers, effect, half_meters, int, lash_out,
    scripted, stat_attack, striker,
};
use crate::param;

#[test]
fn a_passive_is_held_while_its_ability_has_a_rank_and_is_ready() {
    let declared = [Capability::Stats, Capability::Combat, Capability::Abilities];
    let mut game = Abilities::match_of(ScriptLimits::ROOMY, &declared);
    // Before any system builds its queries, as a predicting client registers it.
    Unpredicted::register(&mut game);
    Abilities::load_stats(&mut game);
    // A guard whose shield is Lash Out's damage at its rank: 75, then 100.
    let guard = ModifierData {
        shield: Some(param("damage")),
        ..ModifierData::default()
    };
    Stats::load_modifier(&mut game, PackageIndex::MODE, "guard", &guard, None);
    let mut data = lash_out();
    data.keys.passive = Some(ActionPassiveData {
        modifier: DeclaredName::new("guard").unwrap(),
        while_ready: true,
    });
    let action = Abilities::load(&mut game, "lash_out", &data, LASH_OUT);
    let caster = Abilities::caster(&mut game, action, 0);
    let entity = game.unit_entity(caster);
    let id = Stats::modifier(&game, PackageIndex::MODE, "guard").unwrap();
    let shield = |game: &Match| {
        let modifiers = game.get::<Modifiers>(entity).unwrap();
        let held = modifiers.get(id, Some(caster))?;
        assert!(held.lifetime.held_by(Hold::Passive));
        assert!(held.lifetime.until().is_none());
        let clocks = game.get::<ModifierClocks>(entity).unwrap();
        clocks.shield_of(modifiers, id, Some(caster))
    };
    let learn = |game: &mut Match| {
        let mut slots = game.get_mut::<ActionSlots>(entity).unwrap();
        slots.learn(0);
        game.step();
    };
    // Unlearned, none; at rank 1, the shield of 75; at rank 2, applied again, 100.
    game.step();
    assert_eq!(shield(&game), None);
    learn(&mut game);
    assert_eq!(shield(&game), Some(Num::int(75)));
    learn(&mut game);
    assert_eq!(shield(&game), Some(Num::int(100)));
    // A cast puts it on cooldown for 9000 ms at rank 2, 270 ticks: gone from that tick, back in
    // the 270th after it.
    Abilities::cast(&mut game, caster, ActionTarget::None);
    assert_eq!(shield(&game), None);
    game.steps(269);
    assert_eq!(shield(&game), None);
    game.step();
    assert_eq!(shield(&game), Some(Num::int(100)));
    // As on a predicting client, which held the caster as the server sent it: a cooldown that
    // came while it was held takes the guard away in the first tick it is predicted again, and
    // not only as the cooldown ends, though the times kept the change tick they had then.
    game.entity_mut(entity).insert(Unpredicted);
    let now = game.now();
    let mut times = game.get_mut::<SlotTimes>(entity).unwrap();
    Cooldowns::of(&mut times, None).commit(SlotCommit::cooling(0, now, now.after(Ticks::new(100))));
    game.step();
    assert_eq!(shield(&game), Some(Num::int(100)));
    game.entity_mut(entity).remove::<Unpredicted>();
    game.trigger(PredictionStarted { entity });
    game.step();
    assert_eq!(shield(&game), None);

    // A weapon's passive holds as well, in a match with no abilities: a ward of 40 from its
    // first tick.
    let mut game = Abilities::match_of(
        ScriptLimits::ROOMY,
        &[Capability::Stats, Capability::Combat],
    );
    Abilities::load_stats(&mut game);
    let ward = ModifierData {
        shield: Some(int(40)),
        ..guard
    };
    Stats::load_modifier(&mut game, PackageIndex::MODE, "ward", &ward, None);
    let mut claws = lash_out();
    claws.keys.script = None;
    claws.keys.cooldown_ms = None;
    claws.keys.cost = BTreeMap::new();
    claws.keys.params = BTreeMap::new();
    claws.keys.targeting = Targeting::Unit(vec![FilterData::parse("enemies").unwrap()]);
    claws.keys.range = Some(Ranked::One(RangeField::Range(ActionRange::meters(
        Num::int(2),
    ))));
    claws.section = Box::new(stat_attack());
    claws.keys.passive = Some(ActionPassiveData {
        modifier: DeclaredName::new("ward").unwrap(),
        while_ready: false,
    });
    let claws = Actions::load(&mut game, PackageIndex::MODE, "claws", &claws, None, 1).unwrap();
    let slots = TimedSlots::new(ActionSlots::new([(claws, SlotKind::new(0), Rank::new(1))]));
    let beast = Spawn::named(&game, "combatant", (0, 0, 0))
        .team(Team::new(0))
        .parts(slots)
        .place(&mut game);
    let entity = game.unit_entity(beast);
    game.step();
    let ward = Stats::modifier(&game, PackageIndex::MODE, "ward").unwrap();
    let modifiers = game.get::<Modifiers>(entity).unwrap();
    let clocks = game.get::<ModifierClocks>(entity).unwrap();
    // The beast carries the ward once, of its claws' passive, as its own.
    let carried = modifiers.get(ward, Some(beast)).map(|carried| {
        let instance = carried.instance;
        (instance.source, instance.action, instance.stacks)
    });
    assert_eq!(carried, Some((Some(beast), Some(claws), 1)));
    assert_eq!(
        clocks.shield_of(modifiers, ward, Some(beast)),
        Some(Num::int(40))
    );

    // Two passives that wait for their slots each come back at their own slot's tick: slot 0's
    // guard 10 ticks on, slot 1's ward 50 ticks on, though slot 1 comes later in the unit's slots.
    let mut game = Abilities::match_of(ScriptLimits::ROOMY, &declared);
    Abilities::load_stats(&mut game);
    for (name, shield) in [("guard", 75), ("ward", 40)] {
        let shield = ModifierData {
            shield: Some(int(shield)),
            ..ModifierData::default()
        };
        Stats::load_modifier(&mut game, PackageIndex::MODE, name, &shield, None);
    }
    let waiting = |name: &str, modifier: &str| {
        let mut data = lash_out();
        data.keys.passive = Some(ActionPassiveData {
            modifier: DeclaredName::new(modifier).unwrap(),
            while_ready: true,
        });
        (name.to_owned(), data)
    };
    let [first, second] = [waiting("lash_out", "guard"), waiting("bulwark", "ward")]
        .map(|(name, data)| Abilities::load(&mut game, &name, &data, LASH_OUT));
    let slots = TimedSlots::new(ActionSlots::new([
        (first, SlotKind::new(0), Rank::new(1)),
        (second, SlotKind::new(0), Rank::new(1)),
    ]));
    let parts = (Owner::new(PlayerSlot::new(0)), slots);
    let caster = Spawn::named(&game, "caster", Vec3::ZERO)
        .parts(parts)
        .place(&mut game);
    let entity = game.unit_entity(caster);
    game.step();
    let [guard, ward] =
        ["guard", "ward"].map(|name| Stats::modifier(&game, PackageIndex::MODE, name).unwrap());
    let held = |game: &Match, id| {
        let modifiers = game.get::<Modifiers>(entity).unwrap();
        modifiers.get(id, Some(caster)).is_some()
    };
    assert!(held(&game, guard));
    assert!(held(&game, ward));
    let now = game.now();
    {
        let mut times = game.get_mut::<SlotTimes>(entity).unwrap();
        let mut cooldowns = Cooldowns::of(&mut times, None);
        cooldowns.commit(SlotCommit::cooling(0, now, now.after(Ticks::new(10))));
        cooldowns.commit(SlotCommit::cooling(1, now, now.after(Ticks::new(50))));
    }
    game.step();
    assert!(!held(&game, guard));
    assert!(!held(&game, ward));
    while game.now() < now.after(Ticks::new(10)) {
        game.step();
    }
    game.step();
    assert!(held(&game, guard));
    assert!(!held(&game, ward));
    while game.now() < now.after(Ticks::new(50)) {
        game.step();
    }
    game.step();
    assert!(held(&game, guard));
    assert!(held(&game, ward));
}

#[test]
fn a_cast_applies_a_modifier_from_its_caster_with_its_abilitys_params() {
    let declared = [Capability::Stats, Capability::Combat, Capability::Abilities];
    let mut game = Abilities::match_of(ScriptLimits::ROOMY, &declared);
    Abilities::load_stats(&mut game);
    let mark = ModifierData {
        duration_ms: Some(int(1000)),
        shield: Some(param("damage")),
        ..ModifierData::default()
    };
    Stats::load_modifier(&mut game, PackageIndex::MODE, "mark", &mark, None);
    // Package 1 names its own `mark`, of no shield.
    let other = ModifierData {
        shield: None,
        ..mark
    };
    Stats::load_modifier(&mut game, PackageIndex::new(1), "mark", &other, None);
    let marker = r#"
fn on_resolve(ctx, caster, target) {
    let m = ctx.add_modifier(caster, "mark");
    if m.stacks != 1 { throw "a new modifier's handle has one stack"; }
}
"#;
    let action = Abilities::load(&mut game, "lash_out", &lash_out(), marker);
    // Package 1's own Lash Out, whose script adds package 1's `mark`, loads with the books.
    let own = r#"
fn on_resolve(ctx, caster, target) {
    if caster.has_modifier("mark") { throw "the caster carries no mark of package 1"; }
    ctx.add_modifier(caster, "mark");
}
"#;
    let script = Units::compile_hooked(&mut game, own).unwrap();
    let theirs = Actions::load(
        &mut game,
        PackageIndex::new(1),
        "lash_out",
        &lash_out(),
        Some(script),
        5,
    );
    let caster = Abilities::caster(&mut game, action, 3);
    let entity = game.unit_entity(caster);
    let t = game.resource::<SimTick>().start();
    Abilities::cast(&mut game, caster, ActionTarget::None);
    // From the caster, by Lash Out at rank 3: a shield of its damage there, 125; 1000 ms at 30
    // ticks a second, 30 ticks, so it ends as tick t + 31 starts.
    let id = Stats::modifier(&game, PackageIndex::MODE, "mark").unwrap();
    let modifiers = game.get::<Modifiers>(entity).unwrap();
    let held = modifiers.get(id, Some(caster)).unwrap();
    assert_eq!(
        (held.action, held.rank),
        (Some(action), Rank::new(3).unwrap())
    );
    let clocks = game.get::<ModifierClocks>(entity).unwrap();
    assert_eq!(
        (
            clocks.shield_of(modifiers, id, Some(caster)),
            held.lifetime.until()
        ),
        (Some(Num::int(125)), Some(Tick::new(t.get() + 31)))
    );

    // A cast of package 1's ability means package 1's names: the caster carries package 0's
    // `mark`, not its own, and the cast adds its own beside it.
    let slots = TimedSlots::new(ActionSlots::new([(
        theirs.unwrap(),
        SlotKind::new(0),
        Rank::new(1),
    )]));
    game.entity_mut(entity).insert(slots);
    Abilities::cast(&mut game, caster, ActionTarget::None);
    assert_eq!(Abilities::failed_calls(&mut game), []);
    let book = game.resource::<ModifierBook>();
    let ids = [0, 1].map(|package| {
        book.names()
            .named((PackageIndex::new(package), "mark"))
            .unwrap()
    });
    let modifiers = game.get::<Modifiers>(entity).unwrap();
    let clocks = game.get::<ModifierClocks>(entity).unwrap();
    let carried = ids.map(|id| modifiers.get(id, Some(caster)).is_some());
    let shields = ids.map(|id| clocks.shield_of(modifiers, id, Some(caster)));
    assert_eq!(
        (carried, shields),
        ([true, true], [Some(Num::int(125)), None])
    );
}

/// A match in which a strike stuns its target for 100 ms through the mode's `stunned` tag: each
/// tick's state hash, and whether the target's tags block its moving.
fn stun_run() -> Vec<(StateHash, bool)> {
    let declared = [Capability::Stats, Capability::Combat, Capability::Abilities];
    let mut game = Abilities::match_of(ScriptLimits::ROOMY, &declared);
    Abilities::load_stats(&mut game);
    let stun = ModifierData {
        script: None,
        tags: vec![DeclaredName::new("stunned").unwrap()],
        ..scripted(None, &[])
    };
    Stats::load_modifier(&mut game, PackageIndex::MODE, "stun", &stun, None);
    // Every type loads before the tag book takes their tags.
    let target_type = Units::load_type(
        &mut game,
        TypeScope::Mode,
        "target",
        &UnitTypeCore::default(),
    );
    Abilities::give_combatant(&mut game, target_type);
    let stunned = TagData {
        blocks: vec![Block::Move, Block::Attack, Block::Cast, Block::Use],
        ..TagData::default()
    };
    let effects = BTreeMap::from([(DeclaredName::new("stunned").unwrap(), stunned)]);
    Units::seal_tags(&mut game, &effects);
    let script = r#"fn on_resolve(ctx, caster, target) { ctx.add_modifier(target, "stun", 100); }"#;
    let strike = Abilities::load(&mut game, "strike", &Abilities::strike(), script);
    let caster = Abilities::caster(&mut game, strike, 1);
    let enemy = Spawn::of(target_type, (5, 0, 0))
        .team(Team::new(1))
        .place(&mut game);
    let entity = game.unit_entity(enemy);
    let mut seen = Vec::new();
    for tick in 0..8 {
        if tick == 2 {
            Abilities::cast(&mut game, caster, ActionTarget::Unit(enemy));
        } else {
            game.step();
        }
        let stunned = game
            .get::<UnitTags>(entity)
            .is_some_and(|tags| tags.properties.blocks(Block::Move));
        seen.push((game.state_hash(), stunned));
    }
    seen
}

#[test]
fn a_stun_a_script_applies_blocks_its_target_alike_in_every_run() {
    // The strike resolves in tick 2's Hit and stuns for 100 ms, 3 ticks: the stun holds through
    // tick 2 + 3 = 5, and ends as tick 6 starts.
    let first = stun_run();
    let stunned: Vec<_> = first.iter().map(|&(_, stunned)| stunned).collect();
    assert_eq!(
        stunned,
        [false, false, true, true, true, true, false, false]
    );
    assert_eq!(stun_run(), first);
}

#[test]
fn a_purge_ends_the_applications_of_the_modifiers_that_grant_its_tag_or_of_its_modifier() {
    // Two casters' lists purge `stunned` in tick 0, each from its own target. The first carries
    // a stun from each caster and a slow from the second: both stuns end, whatever their source,
    // and the slow, which grants `slowed`, stays, so its tags no longer stop it moving. The
    // second carries a stun from the first caster that its passive holds and an application
    // renewed, and a stun from the second caster: the application ends, the hold keeps the first
    // stun, as its passive would apply it again, and the second ends.
    let declared = [Capability::Stats, Capability::Combat, Capability::Abilities];
    let mut game = Abilities::match_of(ScriptLimits::ROOMY, &declared);
    Abilities::load_stats(&mut game);
    for (name, tag) in [("slow", "slowed"), ("stun", "stunned")] {
        let data = ModifierData {
            tags: vec![DeclaredName::new(tag).unwrap()],
            ..ModifierData::default()
        };
        Stats::load_modifier(&mut game, PackageIndex::MODE, name, &data, None);
    }
    // Every type loads before the tag book takes their tags.
    let target = Units::load_type(
        &mut game,
        TypeScope::Mode,
        "target",
        &UnitTypeCore::default(),
    );
    Abilities::give_combatant(&mut game, target);
    let stunned = TagData {
        blocks: vec![Block::Move],
        ..TagData::default()
    };
    let effects = BTreeMap::from([(DeclaredName::new("stunned").unwrap(), stunned)]);
    Units::seal_tags(&mut game, &effects);
    let purge = Box::new(PurgeEffectData::Tag(DeclaredName::new("stunned").unwrap()));
    let data = ActionData {
        keys: ActionKeys {
            script: None,
            ..Abilities::strike().keys
        },
        on_resolve: vec![effect(purge, EffectTo::Reached)],
        ..Abilities::strike()
    };
    let action = Actions::load(&mut game, PackageIndex::MODE, "cleanse", &data, None, 1).unwrap();
    Actions::load_effect_lists(&mut game, action, PackageIndex::MODE, &data);
    let [first, second] = [(); 2].map(|()| Abilities::caster(&mut game, action, 1));
    let purge = Box::new(PurgeEffectData::Modifier(
        DeclaredName::new("slow").unwrap(),
    ));
    let data = ActionData {
        on_resolve: vec![effect(purge, EffectTo::Reached)],
        ..data
    };
    let action = Actions::load(&mut game, PackageIndex::MODE, "unslow", &data, None, 1).unwrap();
    Actions::load_effect_lists(&mut game, action, PackageIndex::MODE, &data);
    let [third, fourth] = [(); 2].map(|()| Abilities::caster(&mut game, action, 1));
    let freed = Spawn::of(target, (1, 0, 0))
        .team(Team::new(1))
        .place(&mut game);
    let held = Spawn::of(target, (-1, 0, 0))
        .team(Team::new(1))
        .place(&mut game);
    for source in [first, second] {
        Abilities::give_from(&mut game, freed, source, "stun");
    }
    Abilities::give_from(&mut game, freed, second, "slow");
    let [stun, slow] =
        ["stun", "slow"].map(|name| Stats::modifier(&game, PackageIndex::MODE, name).unwrap());
    Stats::give_modifier(&mut game, held, stun, Applier::from_unit(first).passive());
    Abilities::give_from(&mut game, held, first, "stun");
    Abilities::give_from(&mut game, held, second, "stun");
    game.step();
    let stopped = |game: &Match, id| {
        let entity = game.unit_entity(id);
        game.get::<UnitTags>(entity)
            .is_some_and(|tags| tags.properties.blocks(Block::Move))
    };
    assert_eq!([stopped(&game, freed), stopped(&game, held)], [true, true]);
    Abilities::casts(
        &mut game,
        &[
            (first, ActionTarget::Unit(freed)),
            (second, ActionTarget::Unit(held)),
        ],
    );
    assert_eq!(Abilities::failed_calls(&mut game), []);
    assert_eq!(
        Stats::carried_modifiers(&game, freed),
        [(slow, Some(second))]
    );
    assert_eq!(Stats::carried_modifiers(&game, held), [(stun, Some(first))]);
    assert_eq!([stopped(&game, freed), stopped(&game, held)], [false, true]);
    // A purge of the modifier `slow` ends the slow, which grants no tag it names, and spares the
    // held stun's modifier, of another id.
    Abilities::casts(
        &mut game,
        &[
            (third, ActionTarget::Unit(freed)),
            (fourth, ActionTarget::Unit(held)),
        ],
    );
    assert_eq!(Abilities::failed_calls(&mut game), []);
    assert_eq!(Stats::carried_modifiers(&game, freed), []);
    assert_eq!(Stats::carried_modifiers(&game, held), [(stun, Some(first))]);
}

#[test]
fn a_cast_heals_and_restores_and_a_negative_amount_fails_it() {
    let mut game = abilities_match();
    Abilities::load_stats(&mut game);
    let mender = "
fn on_resolve(ctx, caster, target) {
    ctx.heal(caster, 30);
    ctx.restore(caster, \"mana\", num(20));
}
";
    let action = Abilities::load(&mut game, "lash_out", &lash_out(), mender);
    let caster = Abilities::caster(&mut game, action, 1);
    game.part_mut::<Life>(caster).take(Num::int(460));
    game.part_mut::<Pools>(caster).take(MANA, Num::int(50));
    // From 40 health and 50 mana: 30 healed and 20 restored as the effects apply, then the
    // cost of 35: 70 and 35.
    Abilities::cast(&mut game, caster, ActionTarget::None);
    assert_eq!(
        (Stats::health(&game, caster), Abilities::pool(&game, caster)),
        (70, 35)
    );

    let mut game = abilities_match();
    Abilities::load_stats(&mut game);
    let negative = "fn on_resolve(ctx, caster, target) { ctx.restore(caster, \"mana\", 5); ctx.heal(caster, -1); }";
    let action = Abilities::load(&mut game, "lash_out", &lash_out(), negative);
    let caster = Abilities::caster(&mut game, action, 1);
    Abilities::cast(&mut game, caster, ActionTarget::None);
    let failed = FailedCall {
        id: Some(caster),
        hook: Release::hook("on_resolve"),
        kind: FailureKind::Api(CombatRefusal::NegativeHeal.refused()),
    };
    assert_eq!(Abilities::failed_calls(&mut game), [failed]);
    assert_eq!(Abilities::pool(&game, caster), 100);
}

/// A match of stats, combat, abilities, progression and `more`, with the stats the scaling
/// params name and the track `valor`, a level at 50, which is not the unit's level, and whose
/// gains `ability_power` scales, 0 on a unit no modifier raises.
fn with_valor(more: &[Capability]) -> (Match, TrackId) {
    let declared = [
        Capability::Stats,
        Capability::Combat,
        Capability::Abilities,
        Capability::Progression,
    ];
    let declared: Vec<Capability> = declared.into_iter().chain(more.iter().copied()).collect();
    let mut game = Abilities::match_of(ScriptLimits::ROOMY, &declared);
    Abilities::load_stats(&mut game);
    let valor = TrackData {
        scale: Some(Stat::named("ability_power").unwrap()),
        ..TrackData::new(Thresholds::new([Num::int(50)]).unwrap(), false)
    };
    let tracks = BTreeMap::from([(DeclaredName::new("valor").unwrap(), valor)]);
    Progression::load_tracks(&mut game, &tracks);
    (game, TrackId::new(0))
}

/// 10 experience on `valor`.
fn valor_xp() -> Box<dyn ListedEffect> {
    Box::new(XpEffectData {
        track: DeclaredName::new("valor").unwrap(),
        gives: XpGives::Amount(int(10)),
    })
}

/// The `damage` param as true damage.
fn true_damage() -> Box<dyn ListedEffect> {
    Box::new(DamageEffectData {
        amount: param("damage"),
        kind: DeclaredName::new("true").unwrap(),
        death: None,
    })
}

#[test]
fn an_xp_effect_to_a_unit_without_the_track_fails_its_cast_as_add_xp_does() {
    // Strike's list deals its 50 damage to the unit it aims at, then gives it 10 experience on
    // `valor`: a unit with the track takes both, and the cast pays its 10 mana; a unit without
    // the track fails the cast, which changes nothing, its damage, cost and cooldown included.
    let (mut game, valor) = with_valor(&[]);
    let data = ActionData {
        keys: ActionKeys {
            script: None,
            ..Abilities::strike().keys
        },
        on_resolve: vec![
            effect(true_damage(), EffectTo::Reached),
            effect(valor_xp(), EffectTo::Reached),
        ],
        ..Abilities::strike()
    };
    let action = Actions::load(&mut game, PackageIndex::MODE, "strike", &data, None, 1).unwrap();
    Actions::load_effect_lists(&mut game, action, PackageIndex::MODE, &data);
    let tracked = Spawn::named(&game, "combatant", (1, 0, 0))
        .team(Team::new(1))
        .parts(Experience::new(TrackSet::from([valor])))
        .place(&mut game);
    let untracked = Spawn::named(&game, "combatant", (-1, 0, 0))
        .team(Team::new(1))
        .place(&mut game);
    let [first, second] = [(); 2].map(|()| Abilities::caster(&mut game, action, 1));
    Abilities::cast(&mut game, first, ActionTarget::Unit(tracked));
    assert_eq!(Abilities::failed_calls(&mut game), []);
    let xp = game.part::<Experience>(tracked).get(valor).unwrap().xp;
    assert_eq!(
        (
            Stats::health(&game, tracked),
            xp,
            Abilities::pool(&game, first)
        ),
        (450, Num::int(10), 90)
    );
    Abilities::cast(&mut game, second, ActionTarget::Unit(untracked));
    let failed = FailedCall {
        id: Some(second),
        hook: Release::hook("on_resolve"),
        kind: FailureKind::Api(ProgressionRefusal::NoTrack.refused()),
    };
    assert_eq!(Abilities::failed_calls(&mut game), [failed]);
    assert_eq!(
        (
            Stats::health(&game, untracked),
            Abilities::pool(&game, second)
        ),
        (500, 100)
    );
    assert_eq!(Abilities::time(&game, second).ready_at, Tick::ZERO);
}

#[test]
fn a_track_scales_the_experience_its_unit_gains_by_its_stat_but_not_a_gain_of_levels() {
    // Strike gives the unit it aims at 10 experience on `valor`, and Rise a level on it. Of
    // `ability_power` 0.5, 10 is 10 × 1.5 = 15; of −2, 10 × max(1 − 2, 0) = 0; Rise on a unit of
    // 0.5 gives the 50 its level needs, not 75.
    let (mut game, valor) = with_valor(&[]);
    let mut power = |by: i64, name| {
        let data = ModifierData {
            stats: BTreeMap::from([(
                Stat::named("ability_power").unwrap(),
                StatChange {
                    op: StatOp::Add,
                    value: Number::from(Num::from_bits(by << (Num::FRAC_BITS - 4))),
                },
            )]),
            ..ModifierData::default()
        };
        Stats::load_modifier(&mut game, PackageIndex::MODE, name, &data, None);
        Stats::modifier(&game, PackageIndex::MODE, name).unwrap()
    };
    // Sixteenths: 8 is 0.5, −32 is −2.
    let [half, less] = [(8, "half"), (-32, "less")].map(|(by, name)| power(by, name));
    let mut gives = |gives, name| {
        let xp: Box<dyn ListedEffect> = Box::new(XpEffectData {
            track: DeclaredName::new("valor").unwrap(),
            gives,
        });
        let data = ActionData {
            keys: ActionKeys {
                script: None,
                ..Abilities::strike().keys
            },
            on_resolve: vec![effect(xp, EffectTo::Reached)],
            ..Abilities::strike()
        };
        let action = Actions::load(&mut game, PackageIndex::MODE, name, &data, None, 1).unwrap();
        Actions::load_effect_lists(&mut game, action, PackageIndex::MODE, &data);
        action
    };
    let strike = gives(XpGives::Amount(int(10)), "strike");
    let rise = gives(XpGives::Levels(int(1)), "rise");
    let [raised, lowered, risen] = [half, less, half].map(|modifier| {
        let unit = Spawn::named(&game, "combatant", (1, 0, 0))
            .team(Team::new(1))
            .parts(Experience::new(TrackSet::from([valor])))
            .place(&mut game);
        Stats::apply(&mut game, unit, modifier, None);
        unit
    });
    game.step();
    let casters = [strike, strike, rise].map(|action| Abilities::caster(&mut game, action, 1));
    let targets = [raised, lowered, risen].map(ActionTarget::Unit);
    let casts: Vec<_> = casters.into_iter().zip(targets).collect();
    Abilities::casts(&mut game, &casts);
    assert_eq!(Abilities::failed_calls(&mut game), []);
    let xp = |unit| game.part::<Experience>(unit).get(valor).unwrap().xp;
    assert_eq!(
        [raised, lowered, risen].map(xp),
        [Num::int(15), Num::ZERO, Num::int(50)]
    );
}

#[test]
fn an_xp_effect_to_a_source_that_despawned_fails_its_hit() {
    // A bolt at 0.5 m a tick whose hit deals its 50 damage to the unit it reaches and gives its
    // caster 10 experience on `valor`. The caster despawns as the bolt flies: the hit fails, and
    // the enemy 4 m out takes no damage.
    let (mut game, valor) = with_valor(&[Capability::Projectiles]);
    let bolt = Units::load_type(&mut game, TypeScope::Mode, "bolt", &UnitTypeCore::default());
    let ranged = StraightData {
        range: Some(Num::int(6)),
        ..StraightData::default()
    };
    let flight = ProjectileData::flying_as(Num::int(15), ProjectileFlightData::Line(ranged))
        .wide(half_meters(1));
    Projectiles::load_type(&mut game, bolt, &flight);
    let data = ActionData {
        keys: ActionKeys {
            script: None,
            targeting: Targeting::Direction,
            range: None,
            ..Abilities::strike().keys
        },
        delivery: Some(Box::new(ProjectileDeliveryData {
            projectile: DeclaredName::new("bolt").unwrap(),
            count: NonZeroU8::new(1).unwrap(),
            spread_deg: Num::ZERO,
        })),
        on_hit: vec![
            effect(true_damage(), EffectTo::Reached),
            effect(valor_xp(), EffectTo::Source),
        ],
        ..Abilities::strike()
    };
    let action = Actions::load(&mut game, PackageIndex::MODE, "bolt", &data, None, 1).unwrap();
    Actions::load_effect_lists(&mut game, action, PackageIndex::MODE, &data);
    let caster = Abilities::caster(&mut game, action, 1);
    game.insert_parts(caster, Experience::new(TrackSet::from([valor])));
    let enemy = Spawn::named(&game, "combatant", (4, 0, 0))
        .team(Team::new(1))
        .place(&mut game);
    Abilities::cast(
        &mut game,
        caster,
        ActionTarget::Point(Vec3::from((10, 0, 0))),
    );
    let entity = game.unit_entity(caster);
    game.despawn(entity);
    let mut failed = Vec::new();
    while game.now() < Tick::new(16) {
        game.step();
        failed.extend(Abilities::failed_calls(&mut game));
    }
    let hit = FailedCall {
        id: Some(caster),
        hook: Release::hook("on_hit"),
        kind: FailureKind::Api(ProgressionRefusal::NoTrack.refused()),
    };
    assert_eq!(failed, [hit]);
    assert_eq!(Stats::health(&game, enemy), 500);
}

#[test]
fn combat_events_reach_each_modifier_once_in_their_order() {
    // Every hook fails, so the failures list the calls in the order they ran.
    let log = r#"
fn on_attack(ctx, m, target) { throw "attack"; }
fn on_attack_hit(ctx, m, d) { throw "hit"; }
fn on_damage_taken(ctx, m, d) { throw "taken"; }
fn on_kill(ctx, m, victim) { throw "kill"; }
fn on_takedown(ctx, m, victim) { throw "takedown"; }
fn on_interval(ctx, m) { throw "interval"; }
"#;
    let mut game = abilities_match_with_modifiers(
        log,
        &[
            ("log", scripted(None, &[])),
            ("pulse", scripted(Some(100), &[])),
        ],
    );
    CombatBook::amend(&mut game, |_, book| {
        book.set_assist_window(Some(Ticks::new(10)));
    });
    let striker = striker(500).load(&mut game);
    let victim = Spawn::named(&game, "combatant", (1, 0, 0))
        .team(Team::new(1))
        .place(&mut game);
    let origin = Vec3::from((0, 0, 0));
    let attacker = Abilities::attacker(
        &mut game,
        Spawn::of(striker, origin).team(Team::new(0)),
        victim,
    );
    let assister = Spawn::named(&game, "combatant", (3, 0, 0))
        .team(Team::new(0))
        .place(&mut game);
    let bystander = Spawn::named(&game, "combatant", (9, 0, 0))
        .team(Team::new(1))
        .place(&mut game);
    for unit in [attacker, assister, victim] {
        Abilities::give(&mut game, unit, "log");
    }
    Abilities::give(&mut game, bystander, "pulse");
    // The attacker strikes for 500 as its windup of no ticks ends, in tick 0; the assister
    // struck the victim in tick 0 too.
    let target = game.unit_entity(victim);
    game.resource_scope(|world, index: Mut<'_, EntityIndex>| {
        let mut attackers = world.get_mut::<RecentAttackers>(target).unwrap();
        attackers.record(
            RecentAttack {
                source: assister,
                tick: Tick::new(0),
            },
            &index,
            None,
        );
    });
    game.step();
    assert_eq!(Stats::health(&game, victim), 0);
    assert_eq!(
        Abilities::calls(&mut game),
        [
            (attacker, Release::hook("on_attack")),
            (attacker, Release::hook("on_attack_hit")),
            (victim, Release::hook("on_damage_taken")),
            (attacker, Release::hook("on_kill")),
            (attacker, Release::hook("on_takedown")),
            (assister, Release::hook("on_takedown")),
        ]
    );
    // The pulse of 100 ms, 3 ticks at 30 a second, applied in tick 0: in ticks 3 and 6 alone.
    for tick in 1..=6 {
        game.step();
        let expected = if tick % 3 == 0 {
            vec![(bystander, Release::hook("on_interval"))]
        } else {
            Vec::new()
        };
        assert_eq!(Abilities::calls(&mut game), expected, "tick {tick}");
    }
}

#[test]
fn an_interval_runs_nothing_while_its_carrier_is_dead_and_comes_back_by_its_policy() {
    // A pulse of 100 ms, 3 ticks at 30 a second, held as a passive from tick 0, comes in tick 3.
    // Its carrier is dead in ticks 4 to 12: no hook runs, and its 6, 9 and 12 pass. Back in tick
    // 13, no interval bursts to catch up, and the policy says when it comes: `continue` on its
    // own clock, 15, then 18; `reset` a whole interval after the return, 16, then 19;
    // `fire_and_reset` at the return, 13, then 16 and 19.
    let log = r#"fn on_interval(ctx, m) { throw "interval"; }"#;
    for (policy, expected) in [
        (IntervalRevival::Continue, &[3, 15, 18][..]),
        (IntervalRevival::Reset, &[3, 16, 19]),
        (IntervalRevival::FireAndReset, &[3, 13, 16, 19]),
    ] {
        let pulse = ModifierData {
            interval_revival: policy,
            ..scripted(Some(100), &[])
        };
        let mut game = abilities_match_with_modifiers(log, &[("pulse", pulse)]);
        let mut data = lash_out();
        data.keys.passive = Some(ActionPassiveData {
            modifier: DeclaredName::new("pulse").unwrap(),
            while_ready: false,
        });
        let action = Abilities::load(&mut game, "lash_out", &data, LASH_OUT);
        let caster = Abilities::caster(&mut game, action, 1);
        let entity = game.unit_entity(caster);
        let mut came = Vec::new();
        for tick in 0..20 {
            if tick == 4 {
                game.entity_mut(entity).insert(Dead);
            }
            if tick == 13 {
                game.entity_mut(entity).remove::<Dead>();
            }
            game.step();
            if Abilities::calls(&mut game).contains(&(caster, Release::hook("on_interval"))) {
                came.push(tick);
            }
        }
        assert_eq!(came, expected, "{policy:?}");
    }

    // A match of stats alone, with no combat, runs its modifiers' intervals too: a pulse given
    // in tick 0 comes in ticks 3 and 6.
    let mut game = Abilities::match_of(ScriptLimits::ROOMY, &[Capability::Stats]);
    Abilities::load_stats(&mut game);
    let script = Units::compile_hooked(&mut game, log).unwrap();
    let pulse = scripted(Some(100), &[]);
    Stats::load_modifier(&mut game, PackageIndex::MODE, "pulse", &pulse, Some(script));
    let unit = Spawn::named(&game, "caster", Vec3::ZERO).place(&mut game);
    Abilities::give(&mut game, unit, "pulse");
    let came: Vec<u64> = (0..7)
        .filter(|_| {
            game.step();
            Abilities::calls(&mut game).contains(&(unit, Release::hook("on_interval")))
        })
        .collect();
    assert_eq!(came, [3, 6]);
}

#[test]
fn a_modifier_s_interval_casts_its_action_from_its_source_at_its_carrier() {
    // A sting of an interval of 500 ms, 15 ticks at 30 a second, held 1000 ms, whose interval
    // casts `sting`, 2 of `true` damage to the unit it reaches, from the caster at the target.
    let sting = ModifierData {
        duration_ms: Some(int(1000)),
        interval_action: Some(DeclaredName::new("sting").unwrap()),
        ..scripted(Some(500), &[])
    };
    let mut game = abilities_match_with_modifiers("", &[("stung", sting)]);
    let all = Targeting::Unit(vec![FilterData::parse("all").unwrap()]);
    let damage = DamageEffectData {
        amount: int(2),
        kind: DeclaredName::new("true").unwrap(),
        death: None,
    };
    let data = ActionData {
        section: Box::new(IntervalActionData::default()),
        on_resolve: vec![effect(Box::new(damage), EffectTo::Reached)],
        ..ActionData::of(all, CastData::default())
    };
    let action = Actions::load(&mut game, PackageIndex::MODE, "sting", &data, None, 1).unwrap();
    Actions::load_effect_lists(&mut game, action, PackageIndex::MODE, &data);
    let stung = game
        .resource::<ModifierBook>()
        .names()
        .named((PackageIndex::MODE, "stung"))
        .unwrap();
    ById::<ModifierId, ModifierActions>::amend(&mut game, |_, book| {
        let actions = ModifierActions {
            interval: Some(action),
            start: None,
            expire: None,
        };
        book.set(stung, actions);
    });
    // Applied in tick 0, its interval comes in ticks 15 and 30, each 2 of the target's 500, and
    // it holds 30 ticks, through tick 30. Applied again in tick 20, it keeps its clock, so it
    // comes in 45 too, which its renewed hold reaches. A source of no team acts for no one, so
    // its interval casts nothing. An instance of no source, as an upgrade's, casts from its
    // carrier, which stings itself as the caster stung it. A source gone in tick 20 leaves its
    // side to its carrier, which stings itself in 30 for it (04-capabilities/stats.md, A gone
    // source's side acts through the carrier); applied again in tick 20 from a source gone in
    // 10, the sting has no side to act for, so only the instance of no source stings.
    for (sourced, again, teamless, gone, expected) in [
        (true, None, None, None, &[(15, 498), (30, 496)][..]),
        (
            true,
            Some(20),
            None,
            None,
            &[(15, 498), (30, 496), (45, 494)],
        ),
        (true, None, Some(20), None, &[(15, 498)]),
        (false, None, None, None, &[(15, 498), (30, 496)]),
        (true, None, None, Some(20), &[(15, 498), (30, 496)]),
        (false, Some(20), None, Some(10), &[(15, 498), (30, 496)]),
    ] {
        let caster = Spawn::named(&game, "caster", Vec3::ZERO)
            .team(Team::new(0))
            .place(&mut game);
        let target = Spawn::named(&game, "caster", Vec3::from((3, 0, 0)))
            .team(Team::new(1))
            .place(&mut game);
        let start = game.resource::<SimTick>().start().get();
        let mut last = game.part::<Life>(target).current();
        Stats::apply(&mut game, target, stung, sourced.then_some(caster));
        let mut changes = Vec::new();
        for tick in 0..60 {
            if again == Some(tick) {
                Stats::apply(&mut game, target, stung, Some(caster));
            }
            if teamless == Some(tick) {
                let entity = game.unit_entity(caster);
                game.entity_mut(entity).remove::<Team>();
            }
            if gone == Some(tick) {
                let entity = game.unit_entity(caster);
                game.despawn(entity);
            }
            game.step();
            let life = game.part::<Life>(target).current();
            if life != last {
                changes.push((game.resource::<SimTick>().start().get() - start - 1, life));
                last = life;
            }
        }
        let changes: Vec<(u64, Num)> = changes;
        let expected: Vec<(u64, Num)> = expected
            .iter()
            .map(|&(tick, life)| (tick, Num::int(life)))
            .collect();
        assert_eq!(
            changes, expected,
            "{sourced} {again:?} {teamless:?} {gone:?}"
        );
        assert!(Abilities::failed_calls(&mut game).is_empty());
    }
}

#[test]
fn a_modifier_s_start_casts_its_action_once_from_its_source_or_its_carrier() {
    // A mark held 100 ms, 3 ticks at 30 a second, whose start casts `mark`, 2 of `true` damage to
    // the unit it reaches; beside a modifier of an interval, whose run the starts' comes before;
    // and a marking, whose interval of 100 ms casts `apply`, which gives the unit it reaches a
    // brand after that run, whose start casts `brand`, which gives the unit it reaches the
    // modifier of an interval.
    let mark = ModifierData {
        duration_ms: Some(int(100)),
        start_action: Some(DeclaredName::new("mark").unwrap()),
        ..scripted(None, &[])
    };
    let ticking = scripted(Some(500), &[]);
    let marking = ModifierData {
        interval_action: Some(DeclaredName::new("apply").unwrap()),
        ..scripted(Some(100), &[])
    };
    let brand = ModifierData {
        start_action: Some(DeclaredName::new("brand").unwrap()),
        ..scripted(None, &[])
    };
    let mut game = abilities_match_with_modifiers(
        "",
        &[
            ("branded", brand),
            ("marked", mark),
            ("marking", marking),
            ("ticking", ticking),
        ],
    );
    let all = Targeting::Unit(vec![FilterData::parse("all").unwrap()]);
    let damage = DamageEffectData {
        amount: int(2),
        kind: DeclaredName::new("true").unwrap(),
        death: None,
    };
    let data = ActionData {
        section: Box::new(StartActionData::default()),
        on_resolve: vec![effect(Box::new(damage), EffectTo::Reached)],
        ..ActionData::of(all, CastData::default())
    };
    let action = Actions::load(&mut game, PackageIndex::MODE, "mark", &data, None, 1).unwrap();
    Actions::load_effect_lists(&mut game, action, PackageIndex::MODE, &data);
    let giving = |game: &mut Match, name, section, modifier| {
        let given = ModifierEffectData {
            id: DeclaredName::new(modifier).unwrap(),
            duration_ms: None,
            duration_ms_max: None,
        };
        let all = Targeting::Unit(vec![FilterData::parse("all").unwrap()]);
        let data = ActionData {
            section,
            on_resolve: vec![effect(Box::new(given), EffectTo::Reached)],
            ..ActionData::of(all, CastData::default())
        };
        let action = Actions::load(game, PackageIndex::MODE, name, &data, None, 1).unwrap();
        Actions::load_effect_lists(game, action, PackageIndex::MODE, &data);
        action
    };
    let apply = giving(
        &mut game,
        "apply",
        Box::<IntervalActionData>::default(),
        "branded",
    );
    let brand = giving(
        &mut game,
        "brand",
        Box::<StartActionData>::default(),
        "ticking",
    );
    let named = |game: &Match, name| {
        let book = game.resource::<ModifierBook>();
        book.names().named((PackageIndex::MODE, name)).unwrap()
    };
    let [marked, marking, branded, ticking] =
        ["marked", "marking", "branded", "ticking"].map(|name| named(&game, name));
    ById::<ModifierId, ModifierActions>::amend(&mut game, |_, book| {
        let actions = ModifierActions {
            interval: None,
            start: Some(action),
            expire: None,
        };
        book.set(marked, actions);
        let actions = ModifierActions {
            interval: Some(apply),
            start: None,
            expire: None,
        };
        book.set(marking, actions);
        let actions = ModifierActions {
            interval: None,
            start: Some(brand),
            expire: None,
        };
        book.set(branded, actions);
    });
    let place = |game: &mut Match, x: i32, team| {
        Spawn::named(game, "caster", (x, 0, 0))
            .team(Team::new(team))
            .place(game)
    };
    let caster = place(&mut game, 0, 0);
    let target = place(&mut game, 3, 1);
    let life = |game: &Match, id| game.part::<Life>(id).current();
    // Its start casts it in the tick after its application, from its source at its carrier: 498.
    // An application that refreshes it starts nothing; once it ended, one starts it again: 496.
    Stats::apply(&mut game, target, marked, Some(caster));
    game.step();
    assert_eq!(life(&game, target), Num::int(498));
    Stats::apply(&mut game, target, marked, Some(caster));
    game.step();
    assert_eq!(life(&game, target), Num::int(498));
    for _ in 0..4 {
        game.step();
    }
    assert!(
        game.part::<Modifiers>(target)
            .get(marked, Some(caster))
            .is_none()
    );
    Stats::apply(&mut game, target, marked, Some(caster));
    game.step();
    assert_eq!(life(&game, target), Num::int(496));
    // An instance of no source is its carrier's to cast, at itself: the caster at 498. One of a
    // source of no team casts nothing, as it acts for no one.
    Stats::apply(&mut game, caster, marked, None);
    game.step();
    assert_eq!(life(&game, caster), Num::int(498));
    let teamless = place(&mut game, 6, 0);
    let entity = game.unit_entity(teamless);
    game.entity_mut(entity).remove::<Team>();
    Stats::apply(&mut game, caster, marked, Some(teamless));
    game.step();
    assert_eq!(life(&game, caster), Num::int(498));
    // A brand the marking's interval gives in its fourth tick, past the intervals' run of the
    // starts, casts its start as that tick ends: each tick's brand and modifier of an interval of
    // the unit marked.
    let third = place(&mut game, 9, 1);
    Stats::apply(&mut game, third, marking, Some(caster));
    let mut ticks = Vec::new();
    for _ in 0..5 {
        game.step();
        let held = |id| {
            game.part::<Modifiers>(third)
                .get(id, Some(caster))
                .is_some()
        };
        ticks.push([held(branded), held(ticking)]);
    }
    let (unbranded, branded) = ([false, false], [true, true]);
    assert_eq!(ticks, [unbranded, unbranded, unbranded, branded, branded]);
    assert!(Abilities::failed_calls(&mut game).is_empty());
}

#[test]
fn modifiers_starts_cast_by_their_carriers_ids_not_the_order_they_came_in() {
    // A mark of no source whose start casts `mark`, whose resolve fails: the failures list the
    // casts in the order they ran. Three carriers take it in one tick, the highest id first.
    let mark = ModifierData {
        start_action: Some(DeclaredName::new("mark").unwrap()),
        ..scripted(None, &[])
    };
    let mut game = abilities_match_with_modifiers("", &[("marked", mark)]);
    let failing = r#"fn on_resolve(ctx, caster, target) { throw "mark"; }"#;
    let script = Units::compile_hooked(&mut game, failing).unwrap();
    let all = Targeting::Unit(vec![FilterData::parse("all").unwrap()]);
    let mut data = ActionData {
        section: Box::new(StartActionData::default()),
        ..ActionData::of(all, CastData::default())
    };
    data.keys.script = Some(PackagePath::parse("scripts/mark.rhai").unwrap());
    let action = Actions::load(
        &mut game,
        PackageIndex::MODE,
        "mark",
        &data,
        Some(script),
        1,
    );
    let marked = Stats::modifier(&game, PackageIndex::MODE, "marked").unwrap();
    ById::<ModifierId, ModifierActions>::amend(&mut game, |_, book| {
        let actions = ModifierActions {
            interval: None,
            start: Some(action.unwrap()),
            expire: None,
        };
        book.set(marked, actions);
    });
    let carriers = [0, 3, 6].map(|x| {
        Spawn::named(&game, "caster", (x, 0, 0))
            .team(Team::new(0))
            .place(&mut game)
    });
    assert!(carriers.is_sorted());
    for &carrier in carriers.iter().rev() {
        Stats::apply(&mut game, carrier, marked, None);
    }
    game.step();
    let resolve = Release::hook("on_resolve");
    assert_eq!(
        Abilities::calls(&mut game),
        carriers.map(|carrier| (carrier, resolve))
    );
}

#[test]
fn a_modifier_s_expiry_casts_its_action_as_it_runs_out_and_not_as_it_is_taken() {
    // A fuse held 100 ms, 3 ticks at 30 a second, whose expiry casts `blast`, 2 of `true` damage
    // to the unit it reaches.
    let fuse = ModifierData {
        duration_ms: Some(int(100)),
        expire_action: Some(DeclaredName::new("blast").unwrap()),
        ..scripted(None, &[])
    };
    let mut game = abilities_match_with_modifiers("", &[("fused", fuse)]);
    let all = Targeting::Unit(vec![FilterData::parse("all").unwrap()]);
    let damage = DamageEffectData {
        amount: int(2),
        kind: DeclaredName::new("true").unwrap(),
        death: None,
    };
    let data = ActionData {
        section: Box::new(StartActionData::default()),
        on_resolve: vec![effect(Box::new(damage), EffectTo::Reached)],
        ..ActionData::of(all, CastData::default())
    };
    let action = Actions::load(&mut game, PackageIndex::MODE, "blast", &data, None, 1).unwrap();
    Actions::load_effect_lists(&mut game, action, PackageIndex::MODE, &data);
    let fused = game
        .resource::<ModifierBook>()
        .names()
        .named((PackageIndex::MODE, "fused"))
        .unwrap();
    ById::<ModifierId, ModifierActions>::amend(&mut game, |_, book| {
        let actions = ModifierActions {
            interval: None,
            start: None,
            expire: Some(action),
        };
        book.set(fused, actions);
    });
    let place = |game: &mut Match, x: i32, team| {
        Spawn::named(game, "caster", (x, 0, 0))
            .team(Team::new(team))
            .place(game)
    };
    let caster = place(&mut game, 0, 0);
    let target = place(&mut game, 3, 1);
    let life = |game: &Match, id| game.part::<Life>(id).current();
    let carries = |game: &Match| {
        game.part::<Modifiers>(target)
            .get(fused, Some(caster))
            .is_some()
    };
    // Applied in tick 0, it holds its 3 ticks past it and ends as tick 4 starts, and its expiry
    // casts it from its source at its carrier in that tick: 498.
    Stats::apply(&mut game, target, fused, Some(caster));
    game.steps(4);
    assert!(carries(&game));
    assert_eq!(life(&game, target), Num::int(500));
    game.step();
    assert!(!carries(&game));
    assert_eq!(life(&game, target), Num::int(498));
    // An instance taken before its end casts nothing.
    Stats::apply(&mut game, target, fused, Some(caster));
    game.step();
    Stats::take_modifier(&mut game, target, fused, Some(caster));
    game.steps(5);
    assert_eq!(life(&game, target), Num::int(498));
    // An instance of no source is its carrier's to cast, at itself.
    Stats::apply(&mut game, caster, fused, None);
    game.steps(5);
    assert_eq!(life(&game, caster), Num::int(498));
    assert!(Abilities::failed_calls(&mut game).is_empty());
}

#[test]
fn a_hook_deals_damage_into_the_pass_and_a_chain_16_deep_fails() {
    // An extra attack on each attack that is not one, and a unit that hurts itself again, by its
    // modifier's `echo`, each time it takes damage. An attack and an extra attack name the
    // weapon, the tests' `weapon`; the damage of no action, and an echo's, name none.
    let hooks = r#"
fn on_attack_hit(ctx, m, d) {
    if !d.is_action("weapon") {
        throw "an attack names its weapon";
    }
    if !d.is_extra {
        ctx.attack_hit(d.target);
    }
}
fn on_damage_taken(ctx, m, d) {
    if d.action != () {
        throw "a damage of no action names none";
    }
    ctx.damage(m.carrier, "true", ctx.params.echo);
}
"#;
    let mut game = abilities_match_with_modifiers(
        hooks,
        &[
            ("double", scripted(None, &[])),
            ("echo", scripted(None, &[("echo", 1)])),
        ],
    );
    let striker = striker(30).load(&mut game);
    let victim = Spawn::named(&game, "combatant", (1, 0, 0))
        .team(Team::new(1))
        .place(&mut game);
    let origin = Vec3::from((0, 0, 0));
    let attacker = Abilities::attacker(
        &mut game,
        Spawn::of(striker, origin).team(Team::new(0)),
        victim,
    );
    let echoer = Spawn::named(&game, "combatant", (9, 0, 0))
        .team(Team::new(1))
        .place(&mut game);
    Abilities::give(&mut game, attacker, "double");
    Abilities::give(&mut game, echoer, "echo");
    DamagePass::queue(
        &mut game,
        PassEntry::Damage(Damage {
            source: None,
            target: echoer,
            amount: Num::int(10),
            kind: DamageKind::new(2),
            cause: DamageCause::Effect {
                death: DeathKind::FIRST,
                allegiance: None,
            },
            action: None,
            depth: 0,
            hit: None,
        }),
    );
    game.step();
    // The attack's 30, then the extra attack's 30, which adds none: 500 − 60. The echoer's 10,
    // then an echo of 1 from each hook at depths 1 to 15; the one at 16 fails: 500 − 10 − 15.
    assert_eq!(Stats::health(&game, victim), 440);
    assert_eq!(Stats::health(&game, echoer), 475);
    let failed = FailedCall {
        id: Some(echoer),
        hook: Release::hook("on_damage_taken"),
        kind: FailureKind::Api(ApiError::ChainTooDeep),
    };
    assert_eq!(Abilities::failed_calls(&mut game), [failed]);
}

#[test]
fn a_hook_heal_is_dealt_before_the_rest_of_the_pass() {
    // A unit that heals itself by its modifier's `mend`, twice, each time true damage reaches it.
    let hooks = r#"
fn on_damage_taken(ctx, m, d) {
    if d.kind == "true" {
        ctx.heal(m.carrier, ctx.params.mend);
        ctx.heal(m.carrier, ctx.params.mend);
    }
}
"#;
    let mut game =
        abilities_match_with_modifiers(hooks, &[("mend", scripted(None, &[("mend", 30)]))]);
    let carrier = Spawn::named(&game, "combatant", (0, 0, 0))
        .team(Team::new(1))
        .place(&mut game);
    Abilities::give(&mut game, carrier, "mend");
    for (amount, kind) in [(450, 2), (100, 0)] {
        DamagePass::queue(
            &mut game,
            PassEntry::Damage(Damage {
                source: None,
                target: carrier,
                amount: Num::int(amount),
                kind: DamageKind::new(kind),
                cause: DamageCause::Effect {
                    death: DeathKind::FIRST,
                    allegiance: None,
                },
                action: None,
                depth: 0,
                hit: None,
            }),
        );
    }
    game.step();
    // 500 − 450, then the hook's two heals of 30 before the 100 queued after the 450:
    // 50 + 30 + 30 − 100. Dealt at the end of the queue, they would come after the 100, which
    // kills.
    assert_eq!(Stats::health(&game, carrier), 10);
    assert_eq!(Abilities::failed_calls(&mut game), []);
}

/// A `modifier` of a least of 100 ms and a most of 400 ms holds a draw of whole ticks from 3 to
/// 12, at 30 a second, of each caster's own sequence: each of 8 casters' marks, applied as the
/// tick of their casts runs, ends 4 to 13 ticks after it starts, not all at one tick; a most
/// below the least holds the least, 3 ticks (04-capabilities/stats.md, A modifier's time may be
/// drawn).
#[test]
fn a_modifiers_time_is_drawn_from_its_least_to_its_most_by_each_caster() {
    for (most, ends) in [(400, 4..=13), (50, 4..=4)] {
        let mut game = abilities_match_with_modifiers("", &[("mark", ModifierData::default())]);
        let given = ModifierEffectData {
            id: DeclaredName::new("mark").unwrap(),
            duration_ms: Some(int(100)),
            duration_ms_max: Some(int(most)),
        };
        let all = Targeting::Unit(vec![FilterData::parse("all").unwrap()]);
        let data = ActionData {
            on_resolve: vec![effect(Box::new(given), EffectTo::Reached)],
            ..ActionData::of(all, CastData::default())
        };
        let action = Abilities::load_weapon(&mut game, "mark", &data);
        let mark = Stats::modifier(&game, PackageIndex::MODE, "mark").unwrap();
        let casts: Vec<_> = (1..=8)
            .map(|x| {
                let target = Spawn::named(&game, "combatant", (x, 0, 0)).place(&mut game);
                (Abilities::caster(&mut game, action, 1), target)
            })
            .collect();
        let t = game.resource::<SimTick>().start();
        let aims: Vec<_> = casts
            .iter()
            .map(|&(caster, target)| (caster, ActionTarget::Unit(target)))
            .collect();
        Abilities::casts(&mut game, &aims);
        let held: Vec<u64> = casts
            .iter()
            .map(|&(caster, target)| {
                let modifiers = game.part::<Modifiers>(target);
                let until = modifiers
                    .get(mark, Some(caster))
                    .unwrap()
                    .instance
                    .lifetime
                    .until();
                until.unwrap().get() - t.get()
            })
            .collect();
        assert!(held.iter().all(|ticks| ends.contains(ticks)), "{held:?}");
        if most == 400 {
            assert!(held.iter().any(|&ticks| ticks != held[0]), "{held:?}");
        }
        assert_eq!(Abilities::failed_calls(&mut game), []);
    }
}
