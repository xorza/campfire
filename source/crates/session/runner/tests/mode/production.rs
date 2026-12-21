use std::num::NonZeroU32;

use bevy_ecs::entity_disabling::Disabled;
use campfire_actions::ProgressDues;
use campfire_declarations::ById;
use campfire_mode::internals::ProbeRole;
use campfire_navigation::{PathArrival, PathArrivals};
use campfire_players::GainKind;
use campfire_production::{
    CompletedSites, Gatherer, Load, Node, PlayerSupply, ProductionRefusal, QueuedSpec,
    ResearchHolder, ResearchSpec, Site, SiteProgress, SiteStart, TrainSpec, TypeLimits,
};
use campfire_script::CapabilityRefusal;
use campfire_sim::Position;
use campfire_sim::internals::SimWorldInternals;
use campfire_units::Unfinished;

use super::*;

#[test]
fn a_modes_limits_take_their_counts_and_the_hosts_picks_of_their_options() {
    // The limits `one`, of 1, and `sized`, of the option `size`, of 0 or 3, 3 by default; the
    // options go by name, `bounty` then `size`. A pick of 0 holds no limit of its key, and a mode
    // of no limit gives its match's entity none.
    let picker = "\nfn on_input(ctx, player, name, value) {}\n";
    let mut set = mode_packages(picker);
    set.edit(
        DATA,
        Edit::Append(
            "\n[options.size]\nvalues = [0, 3]\ndefault = 3\n\n[limits.one]\ncount = 1\n\n\
             [limits.sized]\noption = \"size\"\n",
        ),
    );
    let most = |set: &PackageTree, places: Option<&[u8]>| {
        let packages = set.packages();
        let data = packages.data();
        let defaults = HostPicks::defaults(data, 3);
        let picks = match places {
            Some(places) => HostPicks {
                options: OptionPicks::checked(&data.options, places).unwrap(),
                ..defaults
            },
            None => defaults,
        };
        let mut game = MatchBuild::test_target_picked(&packages, 3, &picks);
        Mode::start_held(&mut game).unwrap();
        let entity = game.match_entity().unwrap();
        let limits = game.get::<TypeLimits>(entity);
        limits.map(|limits| limits.most_of_each().to_vec())
    };
    let count = NonZeroU32::new;
    assert_eq!(most(&set, None), Some(vec![count(1), count(3)]));
    assert_eq!(most(&set, Some(&[1, 0])), Some(vec![count(1), None]));
    assert_eq!(most(&mode_packages(picker), None), None);
}

/// A match of the mode of `script` and a barracks of player 0, with 100 mana and a queue of 2,
/// which trains a grunt for 30 mana and 5 gold, in 300 ms, 3 ticks at 10 a second; its slot of the
/// spell kind holds the train from its spawn.
fn barracks_match(script: &str) -> (Match, StableId) {
    let mut set = mode_packages(script);
    set.edit(
        DATA,
        Edit::Append(
            "\n[actions.train_grunt]\nname = \"action-train-grunt\"\nkind = \"train\"\ntargeting = \"none\"\n\
         cost = { mana = 30, gold = 5 }\nwindup_ms = 300\nunit_type = \"grunt\"\n",
        ),
    );
    set.edit(LOCALE, Edit::Append("action-train-grunt = Grunt"));
    set.edit(UNITS, Edit::Append(&stat_type("barracks", &[])));
    set.edit(
        UNITS,
        Edit::Append("production = { queue = 2 }\nslots = { spell = [\"train_grunt\"] }\n"),
    );
    let mut game = started(&set, ScriptLimits::ROOMY).unwrap();
    let owner = Owner::new(PlayerSlot::new(0));
    let barracks = Spawn::named(&game, "barracks", Vec3::ZERO).parts(owner);
    let barracks = barracks.place(&mut game);
    (game, barracks)
}

#[test]
fn the_mode_reads_what_a_unit_of_a_player_it_plays_may_start_and_of_no_other() {
    // Player 0's barracks may train once its player holds 5 gold, as the tick that lists it
    // begins. Before the mode plays player 0 its question fails; once it does, it reads the list
    // as its tick began, which holds nothing until the next tick, and then what the gold given
    // before the tick after changed.
    let (mut game, barracks) = barracks_match("fn on_input(ctx, player, name, value) {}\n");
    Mode::tick_inputs(&mut game, &[]);
    let ask = r#"fn probe(ctx, unit) { ctx.can_start(unit, "train_grunt") }"#;
    let can_start = |game: &mut Match| {
        Mode::probe_as(game, ask, ProbeRole::Mode, barracks, barracks).map(|read| read.as_bool())
    };
    let refused = can_start(&mut game).unwrap_err();
    assert_eq!(refused.kind(), FailureKind::Api(ApiError::NotForRole));
    let play = "fn probe(ctx, unit) { ctx.play_player(ctx.players[0]) }";
    Mode::probe_as(&mut game, play, ProbeRole::Mode, barracks, barracks).unwrap();
    assert_eq!(can_start(&mut game).unwrap(), Some(false));
    Mode::tick_inputs(&mut game, &[]);
    assert_eq!(can_start(&mut game).unwrap(), Some(false));
    let gold = resource("gold").unwrap();
    let mut resources = game.player_resources_mut(PlayerSlot::new(0)).unwrap();
    resources.try_gain(gold, 5, GainKind::Script).unwrap();
    assert_eq!(can_start(&mut game).unwrap(), Some(false));
    Mode::tick_inputs(&mut game, &[]);
    assert_eq!(can_start(&mut game).unwrap(), Some(true));
}

#[test]
fn a_train_pays_at_once_joins_the_queue_and_spawns_its_unit_when_its_time_ends() {
    let picker = "
fn on_input(ctx, player, name, value) {}

fn on_unit_trained(ctx, unit, producer) {
    ctx.state.kind += `${unit.unit_type} of ${producer.unit_type}, then ${producer.queue};`;
}
";
    let (mut game, barracks) = barracks_match(picker);
    let producer = game.unit_entity(barracks);
    let barracks_type = *game.get::<UnitType>(producer).unwrap();
    Mode::tick_inputs(&mut game, &[]);
    let gold = resource("gold").unwrap();
    let player = PlayerSlot::new(0);
    let mut resources = game.player_resources_mut(player).unwrap();
    resources.try_gain(gold, 15, GainKind::Script).unwrap();
    let order = |game: &mut Match| {
        let id = *game.get::<StableId>(producer).unwrap();
        ProgressDues::change(game, id, producer, |progress, dues| {
            progress.order(0, ActionTarget::None, dues);
        })
        .unwrap();
    };
    let paid = |game: &Match| {
        let mana = game.get::<Pools>(producer).unwrap().current(MANA).unwrap();
        let held = game.player_resources(player).unwrap().amount(gold);
        (mana.round(), held)
    };
    let mut grunts = game.query_filtered::<(&UnitType, &Owner, &Position), With<Owner>>();
    let mut trained = |game: &mut Match| {
        let units = grunts.iter(game);
        units
            .filter(|&(&unit_type, ..)| unit_type != barracks_type)
            .count()
    };

    // Tick 0 ran. Ticks 1 and 2 each order a train: each pays 30 mana and 5 gold at once.
    // The first's 3 ticks run from time 1 to time 4, the end of tick 3, so its unit spawns in tick
    // 3's Mode stage; the second's run from then to time 7, tick 6. A third, ordered in tick 3's
    // Act stage, before the first spawns, finds the queue full: nothing is paid.
    let steps = [
        (true, (70, 10), 0),
        (true, (40, 5), 0),
        (true, (40, 5), 1),
        (false, (40, 5), 1),
        // Room again: a third pays, and runs from time 7 to time 10, the end of tick 9.
        (true, (10, 0), 1),
        (false, (10, 0), 2),
        (false, (10, 0), 2),
        // Room again, and 10 mana of 30: the order fails, and nothing is paid.
        (true, (10, 0), 2),
        (false, (10, 0), 3),
        (false, (10, 0), 3),
    ];
    // Each unit trained runs `on_unit_trained` in the tick it spawns, with its producer, whose
    // queue then holds the trains behind it: the second's, the third's, then none.
    let calls = |made| {
        let call = |behind| format!("grunt of barracks, then {behind};");
        let calls = [call(r#"["grunt"]"#), call(r#"["grunt"]"#), call("[]")];
        StateValue::Text(calls[..made].concat())
    };
    for (at, (ordered, expected, made)) in (1..).zip(steps) {
        assert_eq!(game.now().get(), at);
        if ordered {
            order(&mut game);
        }
        Mode::tick_inputs(&mut game, &[]);
        assert_eq!(paid(&game), expected, "tick {at}");
        assert_eq!(trained(&mut game), made, "tick {at}");
        assert_eq!(Mode::field(&game, "kind"), calls(made), "tick {at}");
    }
    // Each grunt stands where the producer stood, its player's, and the queue is empty.
    let position = game.get::<Position>(producer).unwrap().get();
    let made: Vec<_> = grunts
        .iter(&game)
        .filter(|&(&unit_type, ..)| unit_type != barracks_type)
        .map(|(_, owner, grunt_pos)| (owner.player_slot(), grunt_pos.get()))
        .collect();
    assert_eq!(made, [(player, position); 3]);
    assert!(
        game.get::<TrainQueue>(producer)
            .unwrap()
            .entries()
            .is_empty()
    );
    assert_eq!(Mode::failures(&mut game), []);
}

#[test]
fn a_units_queue_reads_its_trains_by_their_types_and_skips_a_research() {
    let script = r#"
fn on_input(ctx, player, name, value) {
    if value == "queue" {
        ctx.state.kind = `${ctx.all_units_tagged("grunt")[0].queue}`;
    }
}
"#;
    // A barracks of a queue of 3 trains a grunt and researches the drill, each in 1500 ms, 15
    // ticks at 10 a second, so none ends here. Ordered a train, the research and a train, its
    // queue reads the two trains' unit type and no name for the research, which makes none
    // (04-capabilities/production.md, What a queue holds is one book of a sum type).
    let mut set = mode_packages(script);
    set.edit(
        DATA,
        Edit::Append(
            "\n[actions.train_grunt]\nname = \"action-train-grunt\"\nkind = \"train\"\n\
             targeting = \"none\"\nwindup_ms = 1500\nunit_type = \"grunt\"\n\n\
             [actions.research_drill]\nname = \"action-research-drill\"\nkind = \"research\"\n\
             targeting = \"none\"\nwindup_ms = 1500\nmodifier = \"drill\"\n",
        ),
    );
    set.edit(
        LOCALE,
        Edit::Append("action-train-grunt = Grunt\naction-research-drill = Drill\n"),
    );
    set.edit(UNITS, Edit::Append(&stat_type("barracks", &[])));
    set.edit(
        UNITS,
        Edit::Append(
            "production = { queue = 3 }\nslots = { spell = [\"train_grunt\", \"research_drill\"] }\n",
        ),
    );
    let mut game = started(&set, ScriptLimits::ROOMY).unwrap();
    let owner = Owner::new(PlayerSlot::new(0));
    let barracks = Spawn::named(&game, "barracks", Vec3::ZERO).parts(owner);
    let barracks = barracks.place(&mut game);
    let producer = game.unit_entity(barracks);
    Mode::tick_inputs(&mut game, &[]);
    for (slot, queued) in [
        (0, r#"["grunt"]"#),
        (1, r#"["grunt"]"#),
        (0, r#"["grunt", "grunt"]"#),
    ] {
        ProgressDues::change(&mut game, barracks, producer, |progress, dues| {
            progress.order(slot, ActionTarget::None, dues);
        })
        .unwrap();
        Mode::tick_inputs(&mut game, &[]);
        Mode::tick_inputs(&mut game, &[(0, input("phase", "queue"))]);
        assert_eq!(Mode::field(&game, "kind"), StateValue::Text(queued.into()));
    }
    let queue = game.get::<TrainQueue>(producer).unwrap();
    assert_eq!(queue.entries().len(), 3);
    assert_eq!(Mode::failures(&mut game), []);
    // The load's book holds the research and the train, by their ids, which go by name, and no
    // other action of the mode, each a cast or an attack.
    let grunt = Units::type_named(&game, "grunt").unwrap();
    let drill = Stats::modifier(&game, PackageIndex::MODE, "drill").unwrap();
    let book = game.resource::<ById<ActionId, QueuedSpec>>();
    let held: Vec<QueuedSpec> = book.values().copied().collect();
    let train = TrainSpec {
        unit_type: grunt,
        at_place: false,
    };
    let research = ResearchSpec {
        modifier: drill,
        holder: ResearchHolder::Player,
    };
    assert_eq!(
        held,
        [QueuedSpec::Research(research), QueuedSpec::Train(train)]
    );
}

#[test]
fn a_script_reads_each_players_supply_and_each_units_load_as_the_view_read_the_match() {
    let script = r#"
fn on_input(ctx, player, name, value) {
    if name == "hero" {
        pick(ctx, player, value);
    } else if value == "load" {
        ctx.state.count = 0;
        for unit in ctx.all_units_tagged("grunt") {
            ctx.state.count = ctx.state.count * 100 + unit.load;
        }
    } else if value == "fill" {
        for unit in ctx.all_units_tagged("grunt") {
            ctx.set_node_amount(unit, 40);
        }
    } else if value == "drain" {
        ctx.set_node_amount(ctx.all_units_tagged("grunt")[0], -1);
    } else if value == "built" {
        ctx.state.kind = "";
        for unit in ctx.all_units_tagged("grunt") {
            ctx.state.kind += `${unit.site_progress ?? "-"} ${unit.node_amount ?? "-"};`;
        }
    } else {
        ctx.state.count = player.supply_used;
        ctx.state.seen = player.supply_cap;
    }
}
"#;
    // Hero X uses 2 and gives 6, of a most of 5; a grunt uses 1.
    let mut set = mode_packages(script);
    set.edit(DATA, Edit::Append("\n[supply]\nmax = 5\n"));
    let hero_slots = "slots = { basic = [\"strike\"] }\n";
    let supplied = format!("{hero_slots}supply = {{ cost = 2, provides = 6 }}\n");
    set.edit(HERO_X, Edit::Replace(hero_slots, &supplied));
    let grunt_death = "combat = { on_death = \"stay\" }\nstate";
    let used = "combat = { on_death = \"stay\" }\nsupply = { cost = 1, provides = 0 }\nstate";
    set.edit(UNITS, Edit::Replace(grunt_death, used));
    let mut game = started(&set, ScriptLimits::ROOMY).unwrap();
    let grunt = Units::type_named(&game, "grunt").unwrap();
    Mode::tick_inputs(&mut game, &[(0, input("hero", "hero-x"))]);
    // Player 0 owns three grunts, one of them dead; player 1 one. The second carries 7 gold, the
    // third gathers and carries nothing.
    let gold = resource("gold").unwrap();
    let loads = [None, Some(7), Some(0), None];
    let mut grunts = Vec::new();
    for ((slot, dead), load) in [(0, false), (0, false), (0, true), (1, false)]
        .into_iter()
        .zip(loads)
    {
        let position = Vec3::ZERO;
        let owner = Owner::new(PlayerSlot::new(slot));
        let id = Spawn::of(grunt, position).parts(owner).place(&mut game);
        grunts.push(id);
        if dead {
            game.insert_parts(id, Dead);
        }
        if let Some(amount) = load {
            let mut gatherer = Gatherer::default();
            gatherer.carry((amount > 0).then_some(Load {
                resource: gold,
                amount,
            }));
            game.insert_parts(id, gatherer);
        }
    }
    // A script reads the supply its player holds, which the server counted as the tick before
    // ended (04-capabilities/production.md, A script reads the supply its player holds): in the
    // tick the grunts spawn, the hero's 2 of a cap of 6 at most 5; a tick later, player 0 uses
    // 2 + 1 + 1 = 4, as its entity holds, and player 1 uses 1 of none. A grunt of player 0's
    // that rides, out of the world and the view's rows, uses 1 more, 5, from the tick after it
    // spawned (04-capabilities/production.md, A rider counts for its player).
    let read = |game: &mut Match, slot: u32| {
        Mode::tick_inputs(game, &[(slot, input("phase", "read"))]);
        (Mode::field(game, "count"), Mode::field(game, "seen"))
    };
    assert_eq!(read(&mut game, 0), (StateValue::Int(2), StateValue::Int(5)));
    assert_eq!(read(&mut game, 0), (StateValue::Int(4), StateValue::Int(5)));
    let player = game.player_entity(PlayerSlot::new(0)).unwrap();
    let held = *game.get::<PlayerSupply>(player).unwrap();
    assert_eq!((held.used(), held.cap()), (4, 5));
    let owner = Owner::new(PlayerSlot::new(0));
    let rider = Spawn::of(grunt, Vec3::ZERO).parts(owner).place(&mut game);
    game.insert_parts(rider, Disabled);
    assert_eq!(read(&mut game, 0).0, StateValue::Int(4));
    assert_eq!(read(&mut game, 0).0, StateValue::Int(5));
    Mode::tick_inputs(&mut game, &[(1, input("phase", "read"))]);
    assert_eq!(
        (Mode::field(&game, "count"), Mode::field(&game, "seen")),
        (StateValue::Int(1), StateValue::Int(0))
    );
    // The loads by stable id, 0, 7, 0 and 0, two digits each: ((0·100 + 7)·100 + 0)·100 + 0.
    Mode::tick_inputs(&mut game, &[(0, input("phase", "load"))]);
    assert_eq!(Mode::field(&game, "count"), StateValue::Int(70_000));
    // The first grunt is a site of 4 ticks, 1 of them done, a share of 1/4; the last a node of
    // 25; the others neither.
    let site = Site::new(SiteStart {
        action: ActionId::new(0),
        rank: Rank::FIRST,
        time: Num::int(4),
        gain: Num::ZERO,
        paid: &[],
        holder: None,
    });
    let mut progress = SiteProgress::default();
    progress.grow(&site, Num::ONE);
    game.insert_parts(grunts[0], (site, progress));
    game.insert_parts(grunts[3], Node::new(25));
    Mode::tick_inputs(&mut game, &[(0, input("phase", "built"))]);
    assert_eq!(
        Mode::field(&game, "kind"),
        StateValue::Text("0.25 -;- -;- -;- 25;".into())
    );
    assert_eq!(Mode::failures(&mut game), []);
    // A set of every grunt's amount sets the node's alone, read a tick later; an amount below 0
    // fails the call.
    Mode::tick_inputs(&mut game, &[(0, input("phase", "fill"))]);
    Mode::tick_inputs(&mut game, &[(0, input("phase", "built"))]);
    assert_eq!(
        Mode::field(&game, "kind"),
        StateValue::Text("0.25 -;- -;- -;- 40;".into())
    );
    assert_eq!(
        game.try_part::<Node>(grunts[3]).map(|node| node.amount()),
        Some(40)
    );
    Mode::tick_inputs(&mut game, &[(0, input("phase", "drain"))]);
    assert_eq!(
        Mode::failures(&mut game),
        [FailureKind::Api(ProductionRefusal::NotAnAmount.refused())]
    );
    // A mode that counts no supply fails the call.
    let mut uncounted = mode_match(script, ScriptLimits::ROOMY);
    Mode::tick_inputs(&mut uncounted, &[(0, input("phase", "read"))]);
    assert_eq!(
        Mode::failures(&mut uncounted),
        [FailureKind::Api(ProductionRefusal::NoSupply.refused())]
    );
}

#[test]
fn completed_sites_then_walkers_at_their_paths_ends_run_their_hooks_and_a_gone_unit_none() {
    let script = "
fn on_input(ctx, player, name, value) {}

fn on_site_complete(ctx, unit) {
    ctx.state.kind += `site ${unit.unit_type};`;
}

fn on_path_end(ctx, unit, path) {
    ctx.state.kind += `${unit.unit_type} at ${path};`;
}
";
    let mut game = mode_match(script, ScriptLimits::ROOMY);
    Mode::tick_inputs(&mut game, &[]);
    let named = |name: &str| {
        let names = game.resource::<MatchNames>();
        names.named((TypeScope::Mode, name)).unwrap()
    };
    let grunt = named("grunt");
    let tower = named("tower");
    let walker = Spawn::of(grunt, Vec3::ZERO).place(&mut game);
    let built = Spawn::of(tower, Vec3::ZERO).place(&mut game);
    let gone = Spawn::of(grunt, Vec3::ZERO).place(&mut game);
    let entity = game.unit_entity(gone);
    game.despawn(entity);
    // The walker's arrival joins before the site's, and the gone unit's of each runs no call: the
    // sites run first all the same.
    let mid = PathId::new(0);
    game.resource_mut::<PathArrivals>()
        .0
        .extend([walker, gone].map(|id| PathArrival { id, path: mid }));
    game.resource_mut::<CompletedSites>()
        .0
        .extend([gone, built]);
    Mode::tick_inputs(&mut game, &[]);
    assert_eq!(
        Mode::field(&game, "kind"),
        StateValue::Text("site tower;grunt at mid;".into())
    );
    assert!(game.resource::<PathArrivals>().0.is_empty());
    assert!(game.resource::<CompletedSites>().0.is_empty());
    assert_eq!(Mode::failures(&mut game), []);
}

#[test]
fn an_income_pays_each_period_from_its_spawn_and_a_capture_once_after_its_first() {
    // A mill of player 0 pays 5 gold each 300 ms, 3 ticks at 10 a second, from its spawn before
    // tick 0, so in ticks 3, 7, 13 and 17 as below, and a capture 20 once its first period
    // ended. Player 1 captures it before tick 4: its clock starts again, so it pays in 7, and the
    // capture pays 20 as it is made. It is unfinished from tick 8 to 12, so tick 10 pays nothing but its
    // clock goes on; player 0 takes it back before tick 14, of no bonus left, so it pays 5 in 17
    // alone. A second mill of player 0 has no owner from tick 1, which keeps its period, so its
    // first ends in 3, paying nothing, and makes its bonus due: player 1 captures it before tick
    // 4 for 20 more, then takes 5 in 7, 10, 13 and 16. Player 0 holds 5 + 5, player 1
    // 20 + 20 + 5 + 5 + 5 + 5 + 5 + 5.
    let mut set = mode_packages("fn on_input(ctx, player, name, value) {}\n");
    set.edit(UNITS, Edit::Append(&stat_type("mill", &[])));
    set.edit(
        UNITS,
        Edit::Append(
            "income = { resource = \"gold\", amount = 5, period_ms = 300, capture = 20 }\n",
        ),
    );
    let mut game = started(&set, ScriptLimits::ROOMY).unwrap();
    let gold = resource("gold").unwrap();
    let held = |game: &Match| {
        [0, 1].map(|player_slot| {
            game.player_resources(PlayerSlot::new(player_slot))
                .unwrap()
                .amount(gold)
        })
    };
    let before = held(&game);
    let mill = Spawn::named(&game, "mill", Vec3::ZERO)
        .owner(PlayerSlot::new(0))
        .place(&mut game);
    let mill = game.unit_entity(mill);
    let second = Spawn::named(&game, "mill", Vec3::ZERO)
        .owner(PlayerSlot::new(0))
        .place(&mut game);
    let second = game.unit_entity(second);
    let side = |game: &mut Match, unit, player_slot: Option<u32>| {
        let owner = player_slot.map(|slot| Owner::new(PlayerSlot::new(slot)));
        let team = Team::new(player_slot.map_or(0, |slot| u8::try_from(slot).unwrap()));
        game.change_side(unit, owner, team);
    };
    let mut paid = Vec::new();
    for tick in 0..18 {
        let was = held(&game);
        match tick {
            1 => side(&mut game, second, None),
            4 => {
                side(&mut game, mill, Some(1));
                side(&mut game, second, Some(1));
            }
            8 => {
                game.entity_mut(mill).insert(Unfinished);
            }
            12 => {
                game.entity_mut(mill).remove::<Unfinished>();
            }
            14 => side(&mut game, mill, Some(0)),
            _ => {}
        }
        Mode::tick_inputs(&mut game, &[]);
        let now = held(&game);
        if now != was {
            paid.push((tick, [now[0] - was[0], now[1] - was[1]]));
        }
    }
    assert_eq!(
        paid,
        [
            (3, [5, 0]),
            (4, [0, 40]),
            (7, [0, 10]),
            (10, [0, 5]),
            (13, [0, 10]),
            (16, [0, 5]),
            (17, [5, 0]),
        ]
    );
    let now = held(&game);
    assert_eq!([now[0] - before[0], now[1] - before[1]], [10, 70]);
}
