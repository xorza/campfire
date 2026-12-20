use campfire_capabilities::Order;
use campfire_harness::{FixedMatch, FixedSession, MatchUnits};
use campfire_math::Num;
use campfire_mode::InputType;
use campfire_orders::{OrdersDirective, Waypoints};
use campfire_package::{LoadProblem, ModePackages, ScriptProblem};
use campfire_script::{ApiError, FailureKind, MemoryRefusal};
use campfire_sim::SimWorld;
use campfire_test_packages::{Edit, PackageTree, TestMode};
use campfire_units::{Destination, GroundPoint};
use campfire_visibility::DataKind;

use super::*;
use crate::bot_script::BotScript;
use crate::bot_script::error::BotScriptError;
use crate::bot_script::tests::Heard;
use crate::order_script::OrderScript;

/// Proving mode with the bot `walker` of `script`, which thinks every 200 ms and gives its own
/// param `hero`, the lancer, over the mode's params.
fn proving(script: &str) -> PackageTree {
    let bots = "\n[bots.walker]\nscript = \"scripts/bot.rhai\"\nthink_ms = 200\n\
                params = { hero = \"hero-lancer\" }\n";
    let mut tree = PackageTree::of(TestMode::Proving);
    tree.edit("modes/proving/data/mode.toml", Edit::Append(bots))
        .edit("modes/proving/scripts/bot.rhai", Edit::Create(script));
    tree
}

/// What one think of the bot `walker` of `packages`, for player slot 0 of `fixed`, from a budget of
/// `operations`, gave, with a memory of its own; or why it gave nothing.
fn think(
    packages: &ModePackages,
    fixed: &mut FixedMatch,
    operations: u64,
) -> Result<Heard, ThinkError> {
    think_on(packages, fixed, operations, &mut ScriptMemory::new())
}

/// What one think of the bot `walker`, as `think` says, with `memory`, gave.
fn think_on(
    packages: &ModePackages,
    fixed: &mut FixedMatch,
    operations: u64,
    memory: &mut ScriptMemory,
) -> Result<Heard, ThinkError> {
    let walker = DeclaredName::new("walker").unwrap();
    let bot = ThinkingBot::new(packages.bot(&walker).unwrap());
    let books = packages.load_books();
    let names = BotNames::new(books);
    let mut view = HeldBotView::new(fixed.game_mut());
    let mut heard = Heard::default();
    let think = Think {
        player_slot: PlayerSlot::new(0),
        now: Tick::new(1),
        budget: &mut Budget::new(operations),
        names: &names,
        view: &mut view,
        buffers: &mut BotBuffers::default(),
        sink: &mut heard,
    };
    bot.think(fixed.game_mut(), memory, think)?;
    Ok(heard)
}

/// What the order script `text` gives in its tick 0 for player slot 0 of `fixed`.
fn scripted(packages: &ModePackages, fixed: &mut FixedMatch, text: &str) -> Heard {
    let books = packages.load_books();
    let names = BotNames::new(books);
    let mut script = BotScript::new(&OrderScript::parse(text).unwrap(), &names).unwrap();
    let mut view = HeldBotView::new(fixed.game_mut());
    let view = view.get(fixed.game());
    let mut heard = Heard::default();
    script.step(
        Tick::new(0),
        PlayerSlot::new(0),
        &view,
        &mut BotBuffers::default(),
        &mut heard,
    );
    heard
}

#[test]
fn a_bots_think_reads_what_it_sees_and_orders_as_an_order_script_does() {
    // The bot reads its own hero, by its param `hero`, its barracks, the mode's param `income`
    // beneath its own, its player's hero choice, the map's three barracks markers, and the enemy
    // heroes its hero's team sees within 50 m: in tick 0 each team sees its own alone. It moves
    // its hero to a point of those counts, (1 hero + 2 barracks, 100 / 100), and trains a guard
    // at its barracks, and a ward at the second marker, a point as a build takes; an order script
    // of the same three orders, the move to its avatar, the hero, gives the same three payloads.
    let script = r#"
fn on_bot_think(ctx) {
    let me = ctx.player;
    let heroes = ctx.own_units(ctx.params.hero);
    let barracks = ctx.own_units("barracks");
    let chose = ctx.chosen(me, "hero");
    let markers = ctx.map.markers("barracks");
    let seen = ctx.find_visible(heroes[0], heroes[0].position, 50, "enemies:avatar");
    if chose != ["hero-lancer"] || markers.len() != 3 || seen.len() != 0 {
        return;
    }
    let x = heroes.len() + barracks.len();
    ctx.order(heroes, #{ orders: #{ move: #{ to: [x, ctx.params.income / 100] } } });
    ctx.order(barracks, #{ orders: #{ slot: #{ slot: "train_guard", target: "none" } } });
    let ward = #{ point: #{ marker: markers[1].name } };
    ctx.order(barracks, #{ orders: #{ slot: #{ slot: "post_ward", target: ward } } });
}
"#;
    let tree = proving(script);
    let (packages, mut fixed) = (
        tree.packages(),
        FixedSession::new(tree.packages(), 2).start(),
    );
    let thought = think(&packages, &mut fixed, 100_000).unwrap();
    let orders = "[[order]]\ntick = 0\ndirective.orders.move.to = [3, 1]\n\
                  [[order]]\ntick = 0\nunits = \"barracks\"\n\
                  directive.orders.slot = { slot = \"train_guard\", target = \"none\" }\n\
                  [[order]]\ntick = 0\nunits = \"barracks\"\ndirective.orders.slot = \
                  { slot = \"post_ward\", target.point = { marker = \"north_barracks_east\" } }\n";
    let expected = scripted(&packages, &mut fixed, orders);
    assert_eq!(thought.sent.len(), 3);
    assert_eq!(thought.sent, expected.sent);
    assert_eq!(thought.unsent, []);
}

#[test]
fn a_bots_think_fails_on_what_is_no_unit_no_directive_not_its_own_or_past_its_budget() {
    // A list with a number in it, a table of no directive, a read of the other player's gold,
    // which its player's client does not receive, and an order to the allies it sees, not all its
    // own, as `can_start` and `is_idle` refuse one, each fail the think, which gives no order.
    for (body, error) in [
        ("ctx.order([1], #{ orders: \"stop\" });", ApiError::NotAUnit),
        (
            "ctx.order(ctx.own_units(\"hero-lancer\"), #{ orders: #{ fly: 1 } });",
            ApiError::NotADirective,
        ),
        (
            "ctx.players[1].resource(\"gold\");",
            ApiError::Unreceived(DataKind::Resources),
        ),
        (
            "let h = ctx.own_units(ctx.params.hero)[0]; \
             ctx.order(ctx.find_visible(h, h.position, 500, \"allies\"), #{ orders: \"stop\" });",
            ApiError::NotForRole,
        ),
    ] {
        let script = format!("fn on_bot_think(ctx) {{ {body} }}");
        let tree = proving(&script);
        let (packages, mut fixed) = (
            tree.packages(),
            FixedSession::new(tree.packages(), 2).start(),
        );
        let failed = think(&packages, &mut fixed, 100_000).unwrap_err();
        let ThinkError::Call(failed) = failed else {
            panic!("{body}: {failed}");
        };
        assert_eq!(failed.kind(), FailureKind::Api(error), "{body}");
    }
    // A think whose budget its loop spends finds the budget spent, which its driver answers by
    // thinking again in the next tick; the same think from a budget that holds it gives its
    // order.
    let script = "fn on_bot_think(ctx) { for i in 0..20 {} ctx.order(ctx.own_units(\"barracks\"), \
                  #{ orders: \"stop\" }); }";
    let tree = proving(script);
    let (packages, mut fixed) = (
        tree.packages(),
        FixedSession::new(tree.packages(), 2).start(),
    );
    let spent = think(&packages, &mut fixed, 10).unwrap_err();
    assert!(
        matches!(spent, ThinkError::Call(CallError::BudgetSpent)),
        "{spent}"
    );
    let held = think(&packages, &mut fixed, 100_000).unwrap();
    assert_eq!(held.sent.len(), 1);
}

#[test]
fn a_bots_think_sends_the_modes_inputs_as_an_order_script_does_or_fails() {
    // The proving mode declares `fund`, an integer, and `pick`, a text: a think's two inputs give
    // the payloads an order script's two give, in the order sent.
    let inputs = "\n[inputs]\nfund = \"int\"\npick = \"string\"\n";
    let with = |body: &str| {
        let mut tree = proving(&format!("fn on_bot_think(ctx) {{ {body} }}"));
        tree.edit("modes/proving/data/mode.toml", Edit::Append(inputs));
        let (packages, fixed) = (
            tree.packages(),
            FixedSession::new(tree.packages(), 2).start(),
        );
        (packages, fixed)
    };
    let (packages, mut fixed) = with("ctx.input(\"fund\", 4000); ctx.input(\"pick\", \"oak\");");
    let thought = think(&packages, &mut fixed, 100_000).unwrap();
    let script = "[[input]]\ntick = 0\nname = \"fund\"\nvalue = 4000\n\
                  [[input]]\ntick = 0\nname = \"pick\"\nvalue = \"oak\"\n";
    let expected = scripted(&packages, &mut fixed, script);
    assert_eq!(thought.inputs.len(), 2);
    assert_eq!(thought.inputs, expected.inputs);
    assert_eq!(thought.sent, []);
    // A name the mode does not declare, and a value of another type, fail as an order script's
    // do; a value of no input's type fails the call.
    let name = |text| DeclaredName::new(text).unwrap();
    let (packages, mut fixed) = with("ctx.input(\"gift\", 1);");
    let undeclared = think(&packages, &mut fixed, 100_000).unwrap_err();
    assert!(
        matches!(&undeclared, ThinkError::Names(BotScriptError::NoInput(of)) if *of == name("gift")),
        "{undeclared}"
    );
    let (packages, mut fixed) = with("ctx.input(\"fund\", \"4000\");");
    let typed = think(&packages, &mut fixed, 100_000).unwrap_err();
    assert!(
        matches!(&typed, ThinkError::Names(BotScriptError::InputType { name: of, declared: InputType::Int }) if *of == name("fund")),
        "{typed}"
    );
    let (packages, mut fixed) = with("ctx.input(\"fund\", #{ a: 1 });");
    let ThinkError::Call(failed) = think(&packages, &mut fixed, 100_000).unwrap_err() else {
        panic!("a table is no input's value");
    };
    assert_eq!(failed.kind(), FailureKind::Api(ApiError::NotAnInput));
}

#[test]
fn a_bot_reads_its_data_file_and_keeps_its_memory_between_thinks() {
    // The walker reads `data/walker.toml` of the mode's package, its tables, lists and values,
    // and counts its thinks in its memory, `this`: each think moves its hero to (10 × the count
    // + the army, the second coordinate of the first build), (13, 2) and then (23, 2), as a think
    // that counts and then spends its budget leaves the memory as it found it. The memory keeps
    // 2,000 names of 8 to 11 bytes, past 1,024 items and 1,024 bytes of text, which each think
    // reads back.
    let data = "army = 3\nname = \"west\"\nflag = true\nrate = \"0.5\"\n\
                build = [{ kind = \"barracks\", at = [1, 2] }, { kind = \"guard\" }]\n";
    let script = r#"
fn on_bot_think(ctx) {
    if !("thinks" in this) {
        let names = [];
        for i in 0..2000 {
            names.push(`script_${i}`);
        }
        this += #{ thinks: 0, names: names };
    }
    this.thinks += 1;
    if this.names.len() != 2000 || this.names[1999] != "script_1999" {
        return;
    }
    let d = ctx.data;
    let build = d.get("build");
    if d.len() != 5 || d.keys() != ["army", "build", "flag", "name", "rate"]
        || d.get("name") != "west" || d.get("flag") != true || d.get("missing") != ()
        || build.len() != 2 || build.at(2) != () || build.at(-1) != () || d.at(0) != ()
        || build.get("kind") != () || build.at(1).get("kind") != "guard" {
        return;
    }
    let x = this.thinks * 10 + d.get("army");
    let hero = ctx.own_units(ctx.params.hero);
    ctx.order(hero, #{ orders: #{ move: #{ to: [x, build.at(0).get("at").at(1)] } } });
}
"#;
    let mut tree = proving(script);
    tree.edit(
        "modes/proving/data/mode.toml",
        Edit::Replace(
            "think_ms = 200\n",
            "think_ms = 200\ndata = \"data/walker.toml\"\n",
        ),
    )
    .edit("modes/proving/data/walker.toml", Edit::Create(data));
    let (packages, mut fixed) = (
        tree.packages(),
        FixedSession::new(tree.packages(), 2).start(),
    );
    let moved = |packages: &ModePackages, fixed: &mut FixedMatch, x: i64| {
        let orders = format!("[[order]]\ntick = 0\ndirective.orders.move.to = [{x}, 2]\n");
        scripted(packages, fixed, &orders).sent
    };
    let mut memory = ScriptMemory::new();
    let first = think_on(&packages, &mut fixed, 100_000, &mut memory).unwrap();
    assert_eq!(first.sent, moved(&packages, &mut fixed, 13));
    let spent = think_on(&packages, &mut fixed, 30, &mut memory).unwrap_err();
    assert!(
        matches!(spent, ThinkError::Call(CallError::BudgetSpent)),
        "{spent}"
    );
    let second = think_on(&packages, &mut fixed, 100_000, &mut memory).unwrap();
    assert_eq!(second.sent, moved(&packages, &mut fixed, 23));
    // A bot of no data file reads `()`, and a think that leaves its memory no table fails.
    let tree = proving("fn on_bot_think(ctx) { if ctx.data == () { this = 1; } }");
    let (packages, mut fixed) = (
        tree.packages(),
        FixedSession::new(tree.packages(), 2).start(),
    );
    let failed = think(&packages, &mut fixed, 100_000).unwrap_err();
    let ThinkError::Call(failed) = failed else {
        panic!("{failed}");
    };
    assert_eq!(failed.kind(), FailureKind::Memory(MemoryRefusal::NoTable));
    // A memory keeps a unit's id, and refuses its handle, which reads only within its call: the
    // first think keeps the hero's id; the second orders the hero to (5, 2) and keeps its handle,
    // and fails, so its order goes nowhere and the memory holds the id alone, as the third,
    // which orders again, finds it.
    let tree = proving(
        "fn on_bot_think(ctx) { let hero = ctx.own_units(ctx.params.hero); \
         if \"unit\" in this { return; } \
         if \"id\" in this { ctx.order(hero, #{ orders: #{ move: #{ to: [5, 2] } } }); \
         this.unit = hero[0]; } else { this.id = hero[0].id; } }",
    );
    let (packages, mut fixed) = (
        tree.packages(),
        FixedSession::new(tree.packages(), 2).start(),
    );
    let mut memory = ScriptMemory::new();
    let first = think_on(&packages, &mut fixed, 100_000, &mut memory).unwrap();
    assert!(first.sent.is_empty(), "{:?}", first.sent);
    for _ in 0..2 {
        let kept = think_on(&packages, &mut fixed, 100_000, &mut memory).unwrap_err();
        let ThinkError::Call(kept) = kept else {
            panic!("{kept}");
        };
        assert_eq!(kept.kind(), FailureKind::Memory(MemoryRefusal::Handle));
    }
}

#[test]
fn a_bot_script_may_use_only_what_a_bots_think_may() {
    // A bot's script that spawns, or reads the avatars, names what no bot's call may, and fails
    // the load.
    for (body, name) in [
        (
            "ctx.spawn_unit(\"guard\", \"north\", vector(0, 0, 0));",
            "spawn_unit",
        ),
        ("ctx.avatars();", "avatars"),
    ] {
        let script = format!("fn on_bot_think(ctx) {{ {body} }}");
        let error = proving(&script).load().unwrap_err();
        let LoadProblem::Script {
            problem: ScriptProblem::UnknownCtx(unknown),
            ..
        } = *error.problem
        else {
            panic!("{body}: {error}");
        };
        assert_eq!(unknown, name, "{body}");
    }
}

#[test]
fn a_bots_think_reads_what_its_units_may_start() {
    // The bot stops its barracks when they may train a guard, for its player's 100 gold, and its
    // hero when it may start its first ability, `fan`, a cast in a direction, which the mode has
    // it learn at the end of tick 0. The holdings count the units the match starts with, so before
    // the first tick the barracks' stop goes alone, and after it the hero's goes too.
    let script = r#"
fn on_bot_think(ctx) {
    let barracks = ctx.own_units("barracks");
    let hero = ctx.own_units(ctx.params.hero)[0];
    if ctx.can_start(barracks[0], "train_guard") {
        ctx.order(barracks, #{ orders: "stop" });
    }
    if ctx.can_start(hero, "fan") {
        ctx.order([hero], #{ orders: "stop" });
    }
}
"#;
    let tree = proving(script);
    let (packages, mut fixed) = (
        tree.packages(),
        FixedSession::new(tree.packages(), 2).start(),
    );
    assert_eq!(think(&packages, &mut fixed, 100_000).unwrap().sent.len(), 1);
    fixed.step();
    assert_eq!(think(&packages, &mut fixed, 100_000).unwrap().sent.len(), 2);
}

#[test]
fn bots_of_one_period_think_each_in_ticks_of_its_own_player_slot() {
    // Every 3 ticks: player slot 0 in ticks 0, 3 and 6, player slot 1 a tick after each, in 1, 4
    // and 7, and player slot 4 a whole period after player slot 1, in its ticks from its own, 4 and
    // 7; every tick, player slot 1 in every tick from its own.
    let thinks = |player_slot: u32, period: u64| {
        let period = Ticks::new(period);
        (0..9)
            .filter(|&tick| {
                PacedBot::in_phase(PlayerSlot::new(player_slot), Tick::new(tick), period)
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(thinks(0, 3), [0, 3, 6]);
    assert_eq!(thinks(1, 3), [1, 4, 7]);
    assert_eq!(thinks(4, 3), [4, 7]);
    assert_eq!(thinks(1, 1), (1..9).collect::<Vec<_>>());
}

#[test]
fn a_paced_bot_thinks_in_its_phase_and_waits_out_a_spent_budget() {
    // The walker thinks every 200 ms, 4 ticks of the proving mode's 20 Hz; player slot 0 in ticks
    // 0, 4 and 8. Out of phase, tick 1 gives nothing. In tick 4 a budget of 10 operations is spent
    // before its loop ends: no order, and the bot waits, so it thinks in tick 5, out of its phase,
    // and gives its stop; in tick 6 it is out of phase again.
    let script = "fn on_bot_think(ctx) { for i in 0..20 {} ctx.order(ctx.own_units(\"barracks\"), \
                  #{ orders: \"stop\" }); }";
    let tree = proving(script);
    let (packages, mut fixed) = (
        tree.packages(),
        FixedSession::new(tree.packages(), 2).start(),
    );
    let walker = DeclaredName::new("walker").unwrap();
    let rate = *fixed.game().resource::<MatchRate>();
    let mut bot = PacedBot::new(ThinkingBot::new(packages.bot(&walker).unwrap()), rate);
    let books = packages.load_books();
    let names = BotNames::new(books);
    let mut view = HeldBotView::new(fixed.game_mut());
    let mut play = |fixed: &mut FixedMatch, tick: u64, operations: u64| {
        let mut heard = Heard::default();
        let think = Think {
            player_slot: PlayerSlot::new(0),
            now: Tick::new(tick),
            budget: &mut Budget::new(operations),
            names: &names,
            view: &mut view,
            buffers: &mut BotBuffers::default(),
            sink: &mut heard,
        };
        bot.play(fixed.game_mut(), think).unwrap();
        heard.sent.len()
    };
    assert_eq!(play(&mut fixed, 1, 100_000), 0);
    assert_eq!(play(&mut fixed, 4, 10), 0);
    assert_eq!(play(&mut fixed, 5, 100_000), 1);
    assert_eq!(play(&mut fixed, 6, 100_000), 0);
}

#[test]
fn a_bots_think_reads_what_an_action_aims_at_and_what_its_units_began() {
    // The lancer's fan aims in a direction, its quake at a point, its snare at none and its attack
    // at a unit; no package names `gone`. Once the hero learned its abilities, the first think
    // finds no action begun and orders the fan, of a windup of 4 ticks; the next finds the fan
    // begun, as its cooldown keeps it from starting again, and stops the hero.
    let script = r#"
fn on_bot_think(ctx) {
    let aims = [ctx.aim("fan"), ctx.aim("quake"), ctx.aim("snare"), ctx.aim("attack")];
    if aims != ["direction", "point", "none", "unit"] || ctx.aim("gone") != () {
        return;
    }
    let hero = ctx.own_units(ctx.params.hero);
    let begun = ctx.begun(hero[0]);
    if begun == "fan" {
        ctx.order(hero, #{ orders: "stop" });
    } else if begun == () && ctx.can_start(hero[0], "fan") {
        ctx.order(hero, #{ orders: #{ slot: #{ slot: "fan", target: #{ point: [5, 0] } } } });
    }
}
"#;
    let tree = proving(script);
    let (packages, mut fixed) = (
        tree.packages(),
        FixedSession::new(tree.packages(), 2).start(),
    );
    fixed.step();
    let first = think(&packages, &mut fixed, 100_000).unwrap();
    assert_eq!(first.sent.len(), 1);
    let _ = fixed.send(0, Tick::new(1), &Order::payload(&first.sent));
    fixed.step();
    let second = think(&packages, &mut fixed, 100_000).unwrap();
    assert_eq!(second.sent.len(), 1);
    assert_ne!(second.sent, first.sent);
}

#[test]
fn a_bots_think_reads_which_of_its_units_stand_idle() {
    // The bot walks its hero to (5, 5) while it stands idle. The first think finds it idle and
    // orders the walk; once the walk applies, the hero has a destination, and the next think
    // finds it busy and orders nothing.
    let script = "
fn on_bot_think(ctx) {
    let hero = ctx.own_units(ctx.params.hero);
    if ctx.is_idle(hero[0]) {
        ctx.order(hero, #{ orders: #{ move: #{ to: [5, 5] } } });
    }
}
";
    let tree = proving(script);
    let (packages, mut fixed) = (
        tree.packages(),
        FixedSession::new(tree.packages(), 2).start(),
    );
    let first = think(&packages, &mut fixed, 100_000).unwrap();
    assert_eq!(first.sent.len(), 1);
    let _ = fixed.send(0, Tick::new(0), &Order::payload(&first.sent));
    fixed.step();
    assert_eq!(think(&packages, &mut fixed, 100_000).unwrap().sent.len(), 0);
}

#[test]
fn a_unit_between_the_points_of_its_path_stands_not_idle() {
    // The hero walks to (2, 0) with a waypoint at (4, 0) after it. Once it stands at (2, 0), its
    // destination reached and its path's point left, the think finds it busy, as its path takes
    // the point the tick after; once it stands at (4, 0), its path done, the think finds it idle
    // (03-game-scripting.md, A unit of a standing order is not idle).
    let script = "
fn on_bot_think(ctx) {
    let hero = ctx.own_units(ctx.params.hero);
    if ctx.is_idle(hero[0]) {
        ctx.order(hero, #{ orders: #{ move: #{ to: [5, 5] } } });
    }
}
";
    let tree = proving(script);
    let (packages, mut fixed) = (
        tree.packages(),
        FixedSession::new(tree.packages(), 2).start(),
    );
    let hero = MatchUnits::of(fixed.game()).hero(0);
    let to = |x| GroundPoint {
        x: Num::int(x),
        z: Num::ZERO,
    };
    let orders = [
        Order::one(hero, OrdersDirective::Move { to: to(2) }),
        Order::one(hero, OrdersDirective::Waypoint { to: to(4) }),
    ];
    let next = fixed.next_tick();
    let _ = fixed.send(0, next, &Order::payload(&orders));
    // The destination and the path's points left, as the hero holds them.
    let walk = |fixed: &FixedMatch| {
        let world = fixed.game();
        let entity = world.entity_of(hero).unwrap();
        let goal = world.get::<Destination>(entity).unwrap().goal();
        let left = world
            .get::<Waypoints>(entity)
            .unwrap()
            .path()
            .map(<[_]>::len);
        (goal.is_some(), left)
    };
    let mut between = false;
    for _ in 0..600 {
        fixed.step();
        match walk(&fixed) {
            (false, Some(1)) => {
                between = true;
                assert_eq!(think(&packages, &mut fixed, 100_000).unwrap().sent.len(), 0);
            }
            (false, None) => break,
            _ => (),
        }
    }
    assert!(between);
    assert_eq!(walk(&fixed), (false, None));
    assert_eq!(think(&packages, &mut fixed, 100_000).unwrap().sent.len(), 1);
}
