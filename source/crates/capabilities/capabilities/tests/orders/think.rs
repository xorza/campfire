//! The AI of `orders`: what a unit's `on_think` sees, orders and costs.

use super::*;

/// The MOBA 3v3's creep and tower AI as they were when these tests were written: the
/// engine's tests keep their own copies, so a change to the MOBA's mode changes none of them.
/// Their matches declare no vision, where every team sees every unit, and bind none of its API:
/// `nearest` takes the place of `ctx.nearest_visible`, the nearest of the units `ctx.find`
/// finds, and no test asks `can_see`.
const CREEP_AI: &str = r#"
fn on_think(ctx, unit) {
    let target = defend_hero(ctx, unit);
    if target == () {
        target = keep_target(unit);
    }
    if target == () {
        target = nearest(ctx, unit, unit.params.aggro_range, "enemies:creep");
    }
    if target == () {
        target = nearest(ctx, unit, unit.params.aggro_range, "enemies:avatar");
    }
    if target == () {
        target = nearest(ctx, unit, unit.params.aggro_range, "enemies:structure");
    }
    if target == () {
        ctx.order_follow_path();
    } else if target != unit.attack_target {
        ctx.order_attack(target);
    }
}

fn defend_hero(ctx, unit) {
    for ally in ctx.find(unit, unit.position, unit.params.help_range, "allies:avatar") {
        for attacker in ally.recent_attackers(unit.params.help_window_ms) {
            if attacker.is_avatar && attacker.is_enemy_of(unit) && in_reach(unit, attacker) {
                return attacker;
            }
        }
    }
    ()
}

fn keep_target(unit) {
    let target = unit.attack_target;
    if target != () && target.is_alive && in_reach(unit, target) {
        target
    } else {
        ()
    }
}

fn in_reach(unit, other) {
    unit.position.is_within(other.position, unit.params.aggro_range)
}
"#;

const TOWER_AI: &str = r#"
fn on_think(ctx, tower) {
    let range = tower.attack_range;
    let target = defend_hero(ctx, tower, range);
    if target == () {
        let current = tower.attack_target;
        if current != () && current.is_alive && tower.position.is_within(current.position, range) {
            target = current;
        }
    }
    if target == () {
        target = nearest(ctx, tower, range, "enemies:creep");
    }
    if target == () {
        target = nearest(ctx, tower, range, "enemies:avatar");
    }
    if target != () && target != tower.attack_target {
        ctx.order_attack(target);
    }
}

fn defend_hero(ctx, tower, range) {
    for ally in ctx.find(tower, tower.position, range, "allies:avatar") {
        for attacker in ally.recent_attackers(tower.params.help_window_ms) {
            if attacker.is_avatar && attacker.is_enemy_of(tower) && tower.position.is_within(attacker.position, range) {
                return attacker;
            }
        }
    }
    ()
}
"#;

/// `nearest` of `CREEP_AI` and `TOWER_AI`: the unit `ctx.find` finds within `range` of `unit`
/// that `filter` selects, nearest it, the first by stable id of those as near.
const NEAREST: &str = "
fn nearest(ctx, unit, range, filter) {
    let nearest = ();
    for other in ctx.find(unit, unit.position, range, filter) {
        if nearest == () || unit.position.distance_to(other.position) < unit.position.distance_to(nearest.position) {
            nearest = other;
        }
    }
    nearest
}
";

/// The script of `source`, an AI that calls `nearest`, with it.
fn ai(source: &str) -> String {
    format!("{source}{NEAREST}")
}

const CAMP_AI: &str = "
fn on_think(ctx, unit) {
    let away = unit.position.distance_to(unit.spawn_position);
    if away > unit.params.leash_range {
        ctx.order_reset();
        return;
    }
    let target = unit.attack_target;
    if target != () && target.is_alive {
        return;
    }
    for attacker in unit.recent_attackers(unit.params.aggro_window_ms) {
        ctx.order_attack(attacker);
        return;
    }
    if away > unit.params.home_slack {
        ctx.order_move(unit.spawn_position);
    }
}
";

const fn meters(value: i64) -> Scalar {
    Scalar::Decimal(Num::int(value))
}

#[test]
fn a_tower_prefers_creeps_and_defends_its_heroes() {
    let mut game = orders_match();
    let hero = Orders::ai_type(&mut game, &["avatar"], &[], None);
    let creep = Orders::ai_type(&mut game, &["creep"], &[], None);
    let window = ("help_window_ms", Scalar::Int(2000));
    let tower_type = Orders::ai_type(
        &mut game,
        &["structure", "tower"],
        &[window],
        Some(&ai(TOWER_AI)),
    );
    // The tower strikes 10 within 5 m, a tick into an attack every 3 ticks. The enemy hero
    // strikes the ally hero, 2 m away, a tick into its attack.
    let foe_hero = Orders::ai_type(&mut game, &["avatar"], &[], None);
    let tower_type = arm(
        &mut game,
        tower_type,
        combatant(1000, 5, 1, 3, 10).on_death(OnDeath::Stay),
    );
    let hero = arm(&mut game, hero, standing());
    let foe_hero = arm(
        &mut game,
        foe_hero,
        combatant(1000, 3, 1, 30, 5).on_death(OnDeath::Stay),
    );
    let creep = arm(&mut game, creep, standing());
    let tower = Spawn::of(tower_type, (0, 0, 0))
        .team(Team::new(1))
        .place(&mut game);
    let ally = Spawn::of(hero, (1, 0, 0))
        .team(Team::new(1))
        .place(&mut game);
    let owner = Owner::new(PlayerSlot::new(0));
    let foe = Spawn::of(foe_hero, (3, 0, 0)).parts(owner).place(&mut game);
    let enemy_creep = Spawn::of(creep, (4, 0, 0)).place(&mut game);
    assert_eq!(tower.get(), 0);

    // The tower thinks every 8 ticks, 250 ms at 30 ticks a second being 7.5, in the ticks that
    // leave its id 0: ticks 0 and 8. In tick 0 no ally was struck: it takes the creep 4 m away
    // over the hero 3 m away. The enemy hero strikes the ally in tick 2, so in tick 8 the tower
    // defends it.
    let mut targets = Vec::new();
    for tick in 0..=9 {
        match tick {
            1 => game.step_with(&[(PlayerSlot::new(0), &attack(foe, ally))]),
            _ => game.step_with(&[]),
        }
        targets.push(
            game.part::<ActionProgress>(tower)
                .attack_target()
                .and_then(AttackAim::unit),
        );
    }
    let expected = [vec![Some(enemy_creep); 8], vec![Some(foe); 2]].concat();
    assert_eq!(targets, expected);
    // Its attacks on the creep start in ticks 0, 3 and 6 and strike a tick later; the next is
    // ready in tick 9, on the hero, and strikes in tick 10.
    assert_eq!(Stats::health(&game, enemy_creep), 970);
    assert_eq!(Stats::health(&game, foe), 1000);
    game.step_with(&[]);
    assert_eq!(Stats::health(&game, foe), 990);
}

#[test]
fn a_creep_takes_an_enemy_structure_last_and_keeps_it() {
    let mut game = orders_match();
    let params = [
        ("aggro_range", meters(7)),
        ("help_range", meters(5)),
        ("help_window_ms", Scalar::Int(2000)),
    ];
    Orders::ai_type(&mut game, &["avatar"], &[], None);
    let structure = Orders::ai_type(&mut game, &["structure"], &[], None);
    let creep = Orders::ai_type(&mut game, &["creep"], &params, Some(&ai(CREEP_AI)));
    let still_creep = Orders::ai_type(&mut game, &["creep"], &[], None);
    for unit_type in [structure, creep, still_creep] {
        arm(&mut game, unit_type, standing());
    }
    let unit = |game: &mut Match, unit_type, team, at| {
        Spawn::of(unit_type, at).team(Team::new(team)).place(game)
    };
    let first = unit(&mut game, creep, 0, Vec3::from((0, 0, 0)));
    let second = unit(&mut game, creep, 0, Vec3::from((0, 0, 20)));
    let tower = unit(&mut game, structure, 1, Vec3::from((5, 0, 0)));
    let wall = unit(&mut game, structure, 1, Vec3::from((0, 0, 24)));
    let rival = unit(&mut game, still_creep, 1, Vec3::from((0, 0, 26)));
    assert_eq!([first, second].map(StableId::get), [0, 1]);

    // The first creep thinks in tick 0: only the tower is in its 7 m, so it takes it. The second
    // thinks in tick 1: the rival creep 6 m away goes before the wall 4 m away.
    game.step_with(&[]);
    assert_eq!(
        game.part::<ActionProgress>(first)
            .attack_target()
            .and_then(AttackAim::unit),
        Some(tower)
    );
    game.step_with(&[]);
    assert_eq!(
        game.part::<ActionProgress>(second)
            .attack_target()
            .and_then(AttackAim::unit),
        Some(rival)
    );
    assert_eq!(
        game.part::<ActionProgress>(wall)
            .attack_target()
            .and_then(AttackAim::unit),
        None
    );

    // A rival creep 3 m from the first creep comes; at its think in tick 8, it keeps the tower.
    unit(&mut game, still_creep, 1, Vec3::from((3, 0, 0)));
    game.run_until(8);
    game.step_with(&[]);
    assert_eq!(
        game.part::<ActionProgress>(first)
            .attack_target()
            .and_then(AttackAim::unit),
        Some(tower)
    );
}

#[test]
fn creeps_think_in_turn_and_take_the_targets_their_script_picks() {
    let mut game = orders_match();
    let hero = Orders::ai_type(&mut game, &["avatar"], &[], None);
    Orders::ai_type(&mut game, &["structure"], &[], None);
    let still_creep = Orders::ai_type(&mut game, &["creep"], &[], None);
    let params = [
        ("aggro_range", meters(7)),
        ("help_range", meters(5)),
        ("help_window_ms", Scalar::Int(2000)),
    ];
    let creep = Orders::ai_type(&mut game, &["creep"], &params, Some(&ai(CREEP_AI)));
    for unit_type in [still_creep, creep] {
        arm(&mut game, unit_type, standing());
    }
    // The foe strikes within 4 m, a tick into its attack.
    let hero = arm(
        &mut game,
        hero,
        combatant(1000, 4, 1, 30, 5).on_death(OnDeath::Stay),
    );
    let unit = |game: &mut Match, unit_type, team, at| {
        Spawn::of(unit_type, at).team(Team::new(team)).place(game)
    };
    let owner = Owner::new(PlayerSlot::new(0));
    let foe = Spawn::of(hero, (3, 0, 0))
        .team(Team::new(1))
        .parts(owner)
        .place(&mut game);
    let first = unit(&mut game, creep, 0, Vec3::from((0, 0, 0)));
    let second = unit(&mut game, creep, 0, Vec3::from((0, 0, 2)));
    let rival = unit(&mut game, still_creep, 1, Vec3::from((6, 0, 0)));
    let ally = unit(&mut game, hero, 0, Vec3::from((0, 0, -1)));
    // Far from everything, with a target it cannot reach.
    let lone = unit(&mut game, creep, 0, Vec3::from((0, 0, 50)));
    ProgressDues::change_unit(&mut game, lone, |progress, dues| {
        progress.set_attack_target(Some(AttackTarget::ordered(AttackAim::Enemy(rival))), dues);
    });
    assert_eq!([first, second, lone].map(StableId::get), [1, 2, 5]);

    // Every 8 ticks, in the ticks that leave their ids: the first creep in ticks 1 and 9, the
    // second in 2 and 10, the lone one in 5. At first each takes the rival creep, 6 m and
    // √40 ≈ 6.32 m away, over the foe, 3 m and √13 ≈ 3.61 m away. The foe strikes their ally in
    // tick 4, so each defends it at its next think. The lone creep's target is beyond its 7 m:
    // with nothing in reach, it goes back to its path.
    let mut targets = Vec::new();
    for tick in 0..=10 {
        match tick {
            3 => game.step_with(&[(PlayerSlot::new(0), &attack(foe, ally))]),
            _ => game.step_with(&[]),
        }
        targets.push([first, second, lone].map(|unit| {
            game.part::<ActionProgress>(unit)
                .attack_target()
                .and_then(AttackAim::unit)
        }));
    }
    let expected: Vec<_> = (0..=10)
        .map(|tick| {
            let first = match tick {
                0 => None,
                1..=8 => Some(rival),
                _ => Some(foe),
            };
            let second = match tick {
                0 | 1 => None,
                2..=9 => Some(rival),
                _ => Some(foe),
            };
            let lone = (tick < 5).then_some(rival);
            [first, second, lone]
        })
        .collect();
    assert_eq!(targets, expected);
}

/// A unit's AI waits while it is dead, and thinks again once it respawns, as `NextThink`'s
/// revival pushes it (04-capabilities/00-overview.md, One due index for each timed process).
#[test]
fn a_units_ai_waits_while_it_is_dead_and_thinks_again_once_it_respawns() {
    let mut game = orders_match();
    let striker = Orders::ai_type(
        &mut game,
        &[],
        &[],
        Some(
            r#"fn on_think(ctx, unit) { ctx.order_attack(ctx.find(unit, unit.position, 20, "enemies")[0]); }"#,
        ),
    );
    let striker = arm(&mut game, striker, standing());
    let still = armed(&mut game, standing(), None);
    let thinker = Spawn::of(striker, (0, 0, 0)).place(&mut game);
    let enemy = Spawn::of(still, (9, 0, 0))
        .team(Team::new(1))
        .place(&mut game);
    // It thinks in tick 0 and takes the enemy as its target.
    game.step_with(&[]);
    assert_eq!(
        game.part::<ActionProgress>(thinker)
            .attack_target()
            .and_then(AttackAim::unit),
        Some(enemy)
    );
    // It dies in tick 1, which ends its target, and waits dead past its next think, in tick 8.
    game.drain_life(thinker);
    for _ in 1..12 {
        game.step_with(&[]);
    }
    assert!(game.try_part::<Dead>(thinker).is_some());
    assert_eq!(
        game.part::<ActionProgress>(thinker)
            .attack_target()
            .and_then(AttackAim::unit),
        None
    );
    // Back at the start of tick 13, it thinks then, as it is past due, and takes its target again.
    let entity = Mode::entity_by_id(&game, thinker.get());
    game.entity_mut(entity)
        .insert(Respawn { at: Tick::new(13) });
    for _ in 12..14 {
        game.step_with(&[]);
    }
    assert!(game.try_part::<Dead>(thinker).is_none());
    assert_eq!(
        game.part::<ActionProgress>(thinker)
            .attack_target()
            .and_then(AttackAim::unit),
        Some(enemy)
    );
}

/// A thinker the scripts' view lacks, here one with no team, stays due, as one whose budget is
/// spent, and thinks once the view holds it again.
#[test]
fn a_thinker_the_view_lacks_stays_due_and_thinks_once_it_holds_it() {
    let mut game = orders_match();
    let thinks = Orders::ai_type(&mut game, &[], &[], Some("fn on_think(ctx, unit) { }"));
    let thinks = arm(&mut game, thinks, standing());
    let thinker = Spawn::of(thinks, (0, 0, 0)).place(&mut game);
    let next = |game: &Match| game.part::<NextThink>(thinker).get().map(Tick::get);
    // It thinks in tick 0, its next in tick 8. With no team from tick 1, it is due since 8
    // through tick 9; back in the view in tick 10, it thinks, its next in 10 + 8 = 18.
    game.step_with(&[]);
    assert_eq!(next(&game), Some(8));
    let entity = Mode::entity_by_id(&game, thinker.get());
    let team = game.entity_mut(entity).take::<Team>().unwrap();
    for _ in 1..10 {
        game.step_with(&[]);
    }
    assert_eq!(next(&game), Some(8));
    game.entity_mut(entity).insert(team);
    game.step_with(&[]);
    assert_eq!(next(&game), Some(18));
}

#[test]
fn an_ai_needs_think_and_orders_its_unit_but_changes_nothing() {
    let mut game = orders_match();
    let ai = AiData {
        ai: ScriptSource::Own(PackagePath::parse("scripts/ai.rhai").unwrap()),
        think_ms: 250,
    };
    for source in [
        "fn thinks(ctx, unit) { }",
        "fn on_think(ctx) { }",
        "fn think(ctx, unit) { }",
    ] {
        let unit_type = Orders::ai_type(&mut game, &[], &[], None);
        let script = Units::compile_hooked(&mut game, source).unwrap();
        let error = Orders::load_ai(&mut game, unit_type, &ai, script).unwrap_err();
        assert!(matches!(error, AiError::NoThink), "{source}: {error:?}");
    }

    let meddle = r#"fn on_think(ctx, unit) {
        for ally in ctx.find(unit, unit.position, 9, "allies") {
            if ally != unit { ctx.heal(ally, 1); }
        }
    }"#;
    let meddler = Orders::ai_type(&mut game, &[], &[], Some(meddle));
    // Every type loads before a unit spawns, as a match's types do.
    let resetter = Orders::ai_type(
        &mut game,
        &[],
        &[],
        Some("fn on_think(ctx, unit) { ctx.order_reset(); }"),
    );
    let striker = Orders::ai_type(
        &mut game,
        &[],
        &[],
        Some(
            r#"fn on_think(ctx, unit) { ctx.order_attack(ctx.find(unit, unit.position, 20, "enemies")[0]); }"#,
        ),
    );
    for unit_type in [meddler, resetter, striker] {
        arm(&mut game, unit_type, standing());
    }
    let still = armed(&mut game, standing(), None);
    // The weapons the strikers learn below, which load with the books: one aims at enemies, the
    // other at allies alone.
    let [at_enemies, at_allies] = ["enemies", "allies"].map(|aim| {
        let weapon = TestWeapon::new(
            Filter::parse(aim, &TagNames::new(Release::engine_tags())).unwrap(),
            ActionRange::meters(Num::int(20)),
            Ticks::new(2),
        );
        Combat::add_weapon(&mut game, weapon)
    });
    let thinker = Spawn::of(meddler, (0, 0, 0)).place(&mut game);
    let ally = Spawn::of(still, (1, 0, 0)).place(&mut game);
    let enemy = Spawn::of(still, (9, 0, 0))
        .team(Team::new(1))
        .place(&mut game);
    ProgressDues::change_unit(&mut game, ally, |progress, dues| {
        progress.set_attack_target(Some(AttackTarget::ordered(AttackAim::Enemy(enemy))), dues);
    });
    assert_eq!(thinker.get(), 0);

    // It thinks in tick 0: the heal of its ally, a change, fails the call, as an AI reads, orders
    // and draws.
    game.step_with(&[]);
    let failures = game.resource_mut::<ScriptFailures>().take_calls();
    assert_eq!(failures.len(), 1);
    assert_eq!(
        (failures[0].id, failures[0].hook),
        (Some(thinker), Release::hook("on_think"))
    );
    assert_eq!(failures[0].kind, FailureKind::Api(ApiError::NotForRole));
    assert_eq!(
        game.part::<ActionProgress>(ally)
            .attack_target()
            .and_then(AttackAim::unit),
        Some(enemy)
    );

    // A unit the mode spawned holds the place it spawned at, so its reset starts.
    let homing = Spawn::of(resetter, (2, 0, 0)).place(&mut game);
    // It thinks first in the tick of its id, 3.
    assert_eq!(homing.get(), 3);
    game.run_until(homing.get());
    game.step_with(&[]);
    assert!(game.resource::<ScriptFailures>().get().is_empty());
    assert!(game.try_part::<Resetting>(homing).is_some());

    // An attack order needs a learned weapon whose filter selects the target. Units 4 and 5 order
    // an attack on the enemy, 9 m off, in ticks 4 and 5: the first's weapon aims at enemies, and
    // attacks; the second's aims only at allies, and its call fails.
    let mut armed = |weapon| {
        let slots = TimedSlots::new(ActionSlots::new([(weapon, SlotKind::new(0), Rank::new(1))]));
        Spawn::of(striker, (0, 0, 0)).parts(slots).place(&mut game)
    };
    let hostile = armed(at_enemies);
    let friendly = armed(at_allies);
    assert_eq!([hostile.get(), friendly.get()], [4, 5]);
    game.run_until(4);
    game.step_with(&[]);
    assert_eq!(
        game.part::<ActionProgress>(hostile)
            .attack_target()
            .and_then(AttackAim::unit),
        Some(enemy)
    );
    assert!(game.resource::<ScriptFailures>().get().is_empty());
    game.step_with(&[]);
    let failures = game.resource_mut::<ScriptFailures>().take_calls();
    assert_eq!(failures.len(), 1);
    assert_eq!(
        (failures[0].id, failures[0].kind),
        (
            Some(friendly),
            FailureKind::Api(OrdersRefusal::NoAttack.refused())
        )
    );
    assert_eq!(
        game.part::<ActionProgress>(friendly)
            .attack_target()
            .and_then(AttackAim::unit),
        None
    );
}

#[test]
fn a_unit_that_finds_the_think_budget_spent_goes_first_next_tick() {
    // A budget of 1500 operations: a spinning call runs its 1000 and fails, which leaves 500; the
    // next is ended past those 500, so its unit stays due.
    let limits = ScriptLimits::new(ScriptLimitsData {
        per_call: NonZeroU64::new(1000).unwrap(),
        player: 1000,
        think: 1500,
        mode: 100_000,
    })
    .unwrap();
    let mut game = orders_match_with(Paths::default(), limits);
    let spinner = Orders::ai_type(&mut game, &[], &[], None);
    // 1 ms is 0.03 ticks, up to 1: both think in every tick.
    let ai = AiData {
        ai: ScriptSource::Own(PackagePath::parse("scripts/ai.rhai").unwrap()),
        think_ms: 1,
    };
    let spin = "fn on_think(ctx, unit) { loop {} }";
    let spin = Units::compile_hooked(&mut game, spin).unwrap();
    Orders::load_ai(&mut game, spinner, &ai, spin).unwrap();
    arm(&mut game, spinner, standing());
    let first = Spawn::of(spinner, (0, 0, 0)).place(&mut game);
    let second = Spawn::of(spinner, (1, 0, 0)).place(&mut game);

    // Tick 0: both due since 0; the first runs, the second finds the budget spent and stays due
    // since 0. Tick 1: the second, due since 0, goes before the first, due since 1, and the
    // first stays due. Tick 2: the first again. Each tick one call fails at its limit, and the
    // other waits; none is lost.
    let next = |game: &Match, id| {
        game.try_part::<NextThink>(id)
            .and_then(|next| next.get())
            .map(Tick::get)
    };
    let mut seen = Vec::new();
    for _ in 0..3 {
        game.step_with(&[]);
        let failures = game.resource_mut::<ScriptFailures>().take_calls();
        let failed: Vec<_> = failures.iter().map(|failure| failure.id).collect();
        for failure in &failures {
            assert_eq!(failure.kind, FailureKind::CallLimit);
        }
        seen.push((failed, next(&game, first), next(&game, second)));
    }
    assert_eq!(
        seen,
        [
            (vec![Some(first)], Some(1), Some(0)),
            (vec![Some(second)], Some(1), Some(2)),
            (vec![Some(first)], Some(3), Some(2)),
        ]
    );
    // A restored unit is due at most its period, here 1 tick, after the tick the match runs
    // next, as a think sets its next a period on; a later tick, which would keep its AI from
    // thinking, fails the check.
    let now = game.resource::<SimTick>().start();
    let entity = game.unit_entity(first);
    let holds = |next: NextThink| next.check(&game, entity);
    assert!(holds(NextThink::FIRST));
    assert!(holds(NextThink::new(now.after(Ticks::new(1)))));
    assert!(!holds(NextThink::new(now.after(Ticks::new(2)))));
}

#[test]
fn a_monster_pulled_past_its_leash_walks_home_ignoring_its_attacker_and_heals() {
    let mut game = orders_match();
    let half = Num::HALF;
    let params = [
        ("leash_range", meters(8)),
        ("home_slack", Scalar::Decimal(half)),
        ("aggro_window_ms", Scalar::Int(5000)),
    ];
    let camp = Orders::ai_type(&mut game, &["camp"], &params, Some(CAMP_AI));
    let home = Vec3::from((0, 0, 0));
    Units::give_type(&mut game, camp, MoveStep::new(half).unwrap());
    let camp = arm(
        &mut game,
        camp,
        combatant(100, 1, 1, 5, 0).on_death(OnDeath::Stay),
    );
    let hero = armed(&mut game, fighter_stats(), Some(meter()));
    let monster = Spawn::of(camp, home).place(&mut game);
    let hero = Spawn::of(hero, (2, 0, 0))
        .team(Team::new(1))
        .owner(PlayerSlot::new(0))
        .place(&mut game);
    assert_eq!(monster.get(), 0);
    let resets = |game: &Match| game.try_part::<Resetting>(monster).is_some();

    // The hero strikes 30 in ticks 2 and 7, then runs from tick 8, a meter a tick. The monster,
    // thinking every 8 ticks, attacks it from tick 8 and follows at half a meter a tick: 4 m out
    // by its think in tick 16, 8 in tick 24, and 12, past its leash of 8, in tick 32: it resets.
    game.step_with(&[(PlayerSlot::new(0), &attack(hero, monster))]);
    game.run_until(8);
    game.step_with(&[(PlayerSlot::new(0), &move_to(hero, 30, 0))]);
    while game.now().get() < 32 {
        game.step_with(&[]);
    }
    assert_eq!(
        game.part::<ActionProgress>(monster)
            .attack_target()
            .and_then(AttackAim::unit),
        Some(hero)
    );
    assert!(!resets(&game));
    game.step_with(&[]);
    assert!(resets(&game));
    assert_eq!(game.part::<Destination>(monster).get(), Some(home));
    assert_eq!(Stats::health(&game, monster), 40);

    // It walks the 12 m home in 24 ticks, to tick 55. At its thinks in ticks 40 and 48, 8 and
    // 4 m out, it attacks the hero that struck it, and the reset ignores the order.
    for _ in 33..=55 {
        game.step_with(&[]);
        assert!(resets(&game));
        assert_eq!(
            game.part::<ActionProgress>(monster)
                .attack_target()
                .and_then(AttackAim::unit),
            None
        );
    }
    assert_eq!(game.part::<Position>(monster).get(), home);
    assert_eq!(Stats::health(&game, monster), 40);
    // Home, its pools fill as tick 56 begins, and its think then takes the hero again.
    game.step_with(&[]);
    assert!(!resets(&game));
    assert_eq!(Stats::health(&game, monster), 100);
    assert_eq!(
        game.part::<ActionProgress>(monster)
            .attack_target()
            .and_then(AttackAim::unit),
        Some(hero)
    );

    // One that dies while it resets stops resetting, and nothing fills its pools.
    let entity = game.unit_entity(monster);
    let mut unit = game.entity_mut(entity);
    unit.get_mut::<Life>().unwrap().take(Num::int(60));
    unit.insert((Resetting, Dead));
    game.step_with(&[]);
    assert!(!resets(&game));
    assert_eq!(Stats::health(&game, monster), 40);
}
