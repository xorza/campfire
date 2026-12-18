use bevy_ecs::resource::Resource;
use bevy_ecs::system::ResMut;
use bevy_ecs::world::Mut;
use campfire_codec::Binary;
use campfire_combat::{CombatRefusal, RecentAttack};
use campfire_common::Tick;
use campfire_script::CapabilityRefusal;
use campfire_sim::internals::SimWorldInternals;
use campfire_sim::{Position, SimEdgeSystems, SimSystems, SimUpdate};
use campfire_values::{DeathKind, Named};

use super::*;

#[test]
fn a_death_reaches_the_mode_and_a_respawn_brings_the_unit_back_at_its_spawn() {
    // The mode spawns as the test mode does, records each death, and respawns the dead 250 ms
    // later: 3 ticks at 10 a second. A probe respawns the first unit with the tag it names.
    let script = r#"
fn on_match_start(ctx) {
    for camp in ctx.map.markers("camp") {
        ctx.spawn_unit(camp.params.unit_type, "neutral", camp.position);
    }
    ctx.spawn_group("a", "mid", PathEnd::Start, ctx.params.group);
    ctx.spawn_group("b", "mid", PathEnd::End, ["grunt"]);
}

fn on_unit_death(ctx, unit, killer, assisters) {
    ctx.state.count += 1;
    ctx.state.kind = unit.unit_type;
    ctx.state.team = killer.team;
    ctx.state.grunts = assisters.len();
    ctx.state.path = assisters[0].team;
    ctx.respawn(unit, 250);
}

fn on_input(ctx, player, name, value) {
    ctx.respawn(ctx.all_units_tagged(value)[0], 100);
}
"#;
    // An assist counts within 1000 ms of the death, 10 ticks.
    let mut set = mode_packages(script);
    let life = "life = \"health\"\n";
    set.edit(
        DATA,
        Edit::Replace(life, &format!("{life}assist_window_ms = 1000\n")),
    );
    let mut game = started(&set, ScriptLimits::ROOMY).unwrap();
    // Units: the tower 0 of a, the neutral grunt 1 at (0, 0), a's grunts 2 and 3, b's grunt 4. The
    // neutral grunt stands at (3, 0) when b's grunt strikes it for its 10 health, in tick 0; a's
    // grunt 2 struck it in the same tick, within the window of 10 ticks.
    let victim = Mode::entity_by_id(&game, 1);
    *game.get_mut::<Position>(victim).unwrap() = Position::from((3, 0, 0));
    let ids: Vec<_> = game
        .resource::<EntityIndex>()
        .iter()
        .map(|(id, _)| id)
        .collect();
    let (one, two, four) = (ids[1], ids[2], ids[4]);
    game.resource_scope(|world, index: Mut<'_, EntityIndex>| {
        let mut attackers = world.get_mut::<RecentAttackers>(victim).unwrap();
        attackers.record(
            RecentAttack {
                source: two,
                tick: Tick::new(0),
            },
            &index,
            None,
        );
    });
    DamagePass::queue(
        &mut game,
        PassEntry::Damage(Damage {
            source: Some(four),
            target: one,
            amount: Num::int(10),
            kind: DamageKind::new(0),
            cause: DamageCause::Effect {
                death: DeathKind::FIRST,
                allegiance: None,
            },
            action: None,
            depth: 0,
            hit: None,
        }),
    );
    Mode::tick_inputs(&mut game, &[]);
    // It died in tick 0 with killer 4 of b and one assister of a: the mode set its respawn for the
    // end of tick 0, 1, plus 3 ticks: the start of tick 4.
    let seen = ["count", "kind", "team", "grunts", "path"].map(|name| Mode::field(&game, name));
    let text = |text: &str| StateValue::Text(text.into());
    assert_eq!(
        seen,
        [
            StateValue::Int(1),
            text("grunt"),
            text("b"),
            StateValue::Int(1),
            text("a"),
        ]
    );
    assert_eq!(
        game.get::<Respawn>(victim),
        Some(&Respawn { at: Tick::new(4) })
    );
    for _ in 1..4 {
        Mode::tick_inputs(&mut game, &[]);
        assert!(game.entity(victim).contains::<Dead>());
    }
    Mode::tick_inputs(&mut game, &[]);
    assert!(!game.entity(victim).contains::<Dead>());
    assert_eq!(
        game.get::<Position>(victim).map(|position| position.get()),
        Some(Vec3::ZERO)
    );
    let life = game.get::<Life>(victim).unwrap();
    assert_eq!(life.current(), Num::int(10));

    // A living unit, and a dead one whose type despawns, cannot respawn.
    Mode::tick_inputs(&mut game, &[(0, input("probe", "tower"))]);
    assert_eq!(
        Mode::failures(&mut game),
        [FailureKind::Api(CombatRefusal::RespawnAlive.refused())]
    );
    let tower = Mode::entity_by_id(&game, 0);
    game.entity_mut(tower).insert(Dead);
    Mode::tick_inputs(&mut game, &[(0, input("probe", "tower"))]);
    assert_eq!(
        Mode::failures(&mut game),
        [FailureKind::Api(CombatRefusal::RespawnDespawns.refused())]
    );
}

/// The ticks a pass between two stages ran in, one count each pass.
#[derive(Resource, Debug, Default)]
struct GapRuns(u32);

#[test]
fn a_match_ends_once_and_then_no_stage_and_no_pass_between_them_runs() {
    // A timer counts every tick; inputs end the match.
    let script = r#"
fn on_match_start(ctx) {
    ctx.every("every", 100);
    ctx.spawn_group("a", "mid", PathEnd::Start, ["grunt"]);
}

fn on_timer(ctx, name, data) {
    ctx.state.count += 1;
}

fn on_input(ctx, player, name, value) {
    if name == "probe" {
        let running = ctx.result == ();
        ctx.win(value);
        let won = ctx.result;
        if running && !won.is_draw && won.winner == "a" {
            ctx.state.count += 10;
        }
        ctx.draw();
        if ctx.result.winner == "a" {
            ctx.state.count += 100;
        }
    } else if name == "hero" {
        ctx.win(value);
    } else {
        ctx.draw();
        if ctx.result.is_draw && ctx.result.winner == () {
            ctx.state.count += 1000;
        }
    }
}
"#;
    // The first end of a call names the result, which `ctx.result` reads from then on, `()`
    // before; a second end does nothing, so the call's other effects apply: team a wins in tick
    // 0, the count takes its 10 and 100, and the timer, of a stage past the end, counts nothing.
    let mut game = mode_match(script, ScriptLimits::ROOMY);
    Mode::tick_inputs(&mut game, &[(0, input("probe", "a"))]);
    assert!(Mode::failures(&mut game).is_empty());
    let end = MatchEnd::new(Tick::new(0), MatchResult::Won(Team::new(0)));
    assert_eq!(game.match_end(), Some(end));
    assert_eq!(Mode::field(&game, "count"), StateValue::Int(110));

    // A team the mode does not have fails the call, which ends nothing. The timer fires at the
    // end of ticks 0 and 1.
    let mut game = mode_match(script, ScriptLimits::ROOMY);
    Mode::tick_inputs(&mut game, &[]);
    Mode::tick_inputs(&mut game, &[(0, input("hero", "z"))]);
    assert_eq!(
        Mode::failures(&mut game),
        [FailureKind::Api(ApiError::Unknown(Team::NAMES))]
    );
    assert!(game.match_end().is_none());
    assert_eq!(Mode::field(&game, "count"), StateValue::Int(2));

    // A pass in each gap between stages counts its runs: the gap before the first stage and
    // the one after each of the nine.
    game.init_resource::<GapRuns>();
    game.schedule_scope(SimUpdate, |_, schedule| {
        let count = |mut runs: ResMut<'_, GapRuns>| runs.0 += 1;
        schedule.add_systems(count.in_set(SimEdgeSystems::Start));
        for stage in SimSystems::ALL {
            schedule.add_systems(count.in_set(SimEdgeSystems::After(stage)));
        }
    });

    // Team b wins in the Inputs stage of tick 2, so no later stage of tick 2 runs: a's grunt,
    // 1, sent 5 m away, stands where it is, and the timer counts no more. Of the gaps, the one
    // before Inputs runs in tick 2, and the one after it, Inputs' closing set: 2 runs. In tick 3
    // nothing runs, the input to end again included.
    let grunt = Mode::entity_by_id(&game, 1);
    let mut destination = game.get_mut::<Destination>(grunt).unwrap();
    *destination = Destination::to(Some(Vec3::from((5, 0, 0))));
    let before = Mode::spawned_units(&game);
    Mode::tick_inputs(&mut game, &[(0, input("hero", "b"))]);
    let end = MatchEnd::new(Tick::new(2), MatchResult::Won(Team::new(1)));
    assert_eq!(game.match_end(), Some(end));
    Mode::tick_inputs(&mut game, &[(0, input("phase", "draw"))]);
    assert!(Mode::failures(&mut game).is_empty());
    assert_eq!(game.match_end(), Some(end));
    assert_eq!(Mode::spawned_units(&game), before);
    assert_eq!(Mode::field(&game, "count"), StateValue::Int(2));
    assert_eq!(game.resource::<SimTick>().start(), Tick::new(4));
    assert_eq!(game.resource::<GapRuns>().0, 2);

    // The grunt walks, so `keep_in_bounds`, in the gap after Collide, would clamp it back into
    // the bounds; past the end it stays where it is put.
    assert!(game.entity(grunt).contains::<MoveStep>());
    let away = Vec3::from((10_000, 0, 0));
    *game.get_mut::<Position>(grunt).unwrap() = Position::from(away);
    Mode::tick_inputs(&mut game, &[]);
    assert_eq!(
        game.get::<Position>(grunt).map(|position| position.get()),
        Some(away)
    );
    assert_eq!(game.resource::<GapRuns>().0, 2);

    // A draw has no winner: the count takes its 1000.
    let mut game = mode_match(script, ScriptLimits::ROOMY);
    Mode::tick_inputs(&mut game, &[(0, input("phase", "draw"))]);
    let draw = MatchEnd::new(Tick::new(0), MatchResult::Draw);
    assert_eq!(game.match_end(), Some(draw));
    assert_eq!(Mode::field(&game, "count"), StateValue::Int(1000));
}

#[test]
fn a_save_asks_for_the_boundary_that_ends_its_tick() {
    // The start asks for a save at boundary 0, before the first tick, and sets a timer of 1 ms,
    // which fires at the end of tick 0 and asks for boundary 1; an input in tick 1, whose call
    // counts its time from the tick's start, asks for the boundary that ends its tick, 2.
    let script = r#"
fn on_match_start(ctx) {
    ctx.save();
    ctx.after("later", 1);
}

fn on_timer(ctx, name, data) {
    ctx.save();
}

fn on_input(ctx, player, name, value) {
    ctx.save();
}
"#;
    let mut game = mode_match(script, ScriptLimits::ROOMY);
    assert_eq!(game.save_asked(), Some(Tick::new(0)));
    Mode::tick_inputs(&mut game, &[]);
    assert_eq!(game.save_asked(), Some(Tick::new(1)));
    Mode::tick_inputs(&mut game, &[(0, input("hero", "a"))]);
    assert_eq!(Mode::failures(&mut game), []);
    assert_eq!(game.save_asked(), Some(Tick::new(2)));
}

#[test]
fn a_bounty_share_is_a_decimal_from_0_to_1_and_of_a_mode_of_a_bounty() {
    // The test mode gives no `[bounty]`: a share fails its call, text of no share from 0 to 1
    // first for its text.
    let start = |share: &str| {
        let script =
            format!("fn on_match_start(ctx) {{ ctx.set_bounty_share(ctx.players[0], {share}); }}");
        started(&mode_packages(&script), ScriptLimits::ROOMY)
            .unwrap_err()
            .kind()
    };
    for refused in ["\"-0.5\"", "\"1.5\"", "\"0.0000000001\"", "\"half\""] {
        assert_eq!(
            start(refused),
            FailureKind::Api(ModeRefusal::NotAShare.refused()),
            "{refused}"
        );
    }
    assert_eq!(
        start("\"0.5\""),
        FailureKind::Api(ModeRefusal::NoBounty.refused())
    );
    // A listed raise of a share fails its call alike, as a modifier's start runs it.
    let mut tree = mode_packages(
        "fn on_match_start(ctx) {\n    \
         let grunt = ctx.spawn_unit(\"grunt\", \"a\", ctx.map.markers(\"camp\")[0].position);\n    \
         ctx.add_modifier(grunt, \"raise\");\n}\n",
    );
    tree.edit(
        DATA,
        Edit::Append(
            "\n[modifiers.raise]\nstart_action = \"raise\"\n\n[actions.raise]\nkind = \"start\"\n\
             targeting = \"all\"\n\n[[actions.raise.on_resolve]]\nbounty_share = { share = \"0.5\" }\n",
        ),
    );
    let mut game = started(&tree, ScriptLimits::ROOMY).unwrap();
    Mode::tick_inputs(&mut game, &[]);
    assert_eq!(
        Mode::failures(&mut game),
        [FailureKind::Api(ModeRefusal::NoBounty.refused())]
    );
}

#[test]
fn a_player_whose_units_are_on_two_teams_holds_once() {
    // A mode whose victory counts grunts, and player slot 0 with a living grunt on each of two
    // teams as the match starts: no spawn makes the second, whose owner does not play for its
    // team, so it is its team's part written over one.
    let mut tree = mode_packages(SCRIPT);
    tree.edit(DATA, Edit::Append("[victory]\ncounts = \"grunt\"\n"));
    let mut game = installed(&tree, ScriptLimits::ROOMY);
    let [_, other] = [(); 2].map(|()| {
        Spawn::named(&game, "grunt", (20, 0, 20))
            .team(Team::new(0))
            .owner(PlayerSlot::new(0))
            .place(&mut game)
    });
    game.insert_parts(other, Team::new(1));
    Mode::start_held(&mut game).unwrap();
    // The list holds the slot once, so it decodes again, where a slot twice does not.
    let holders = game.resource::<VictoryHolders>();
    let once = vec![PlayerSlot::new(0)];
    assert_eq!(Binary::encode(holders), Binary::encode(&once));
    assert!(Binary::decodes_again(holders));
    let twice = Binary::encode(&vec![PlayerSlot::new(0); 2]);
    assert!(Binary::decode::<VictoryHolders>(&twice).is_err());

    // On a map its scripts alone end, the mode's victory counts no player.
    tree.edit(MAP, Edit::Set("victory", "\"scripts\""));
    let mut game = installed(&tree, ScriptLimits::ROOMY);
    Spawn::named(&game, "grunt", (20, 0, 20))
        .team(Team::new(0))
        .owner(PlayerSlot::new(0))
        .place(&mut game);
    Mode::start_held(&mut game).unwrap();
    let none: Vec<PlayerSlot> = Vec::new();
    assert_eq!(
        Binary::encode(game.resource::<VictoryHolders>()),
        Binary::encode(&none)
    );
}
