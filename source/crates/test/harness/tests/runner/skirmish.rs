//! Zero Hour's skirmish, its rules package's script played by a test mode (09-zero-hour.md, Eight
//! teams, one player each by default; 09-zero-hour.md, Defeat by the last building that counts).

use bevy_ecs::entity_disabling::Disabled;
use bevy_ecs::world::World;
use campfire_actions::{ActionTarget, Actions, BarredOrder, PlayerBars, UnitCommand};
use campfire_capabilities::Order;
use campfire_combat::{ArmorBook, Combat, DamageCause, OnDeath};
use campfire_common::PlayerSlot;
use campfire_declarations::ById;
use campfire_harness::{FixedMatch, FixedSession, MatchUnits};
use campfire_math::{Num, Vec3};
use campfire_mode::{
    Choices, InputValue, MatchEnd, MatchPicks, ModeInput, ModeWorld, Offer, PlayerSlotPick,
    PlayerSlotPicks, TeamPick,
};
use campfire_orders::{GuardTargets, OrderDropCause, OrdersDirective};
use campfire_players::{DroppedOrders, HeldOut, PlayersWorld};
use campfire_production::{Production, ProductionDirective, ProductionDropCause, TrainQueue};
use campfire_progression::PlayerExperience;
use campfire_protocol::{Outcome, PlayerSlotPlan, SessionLog};
use campfire_runner::{MatchBuild, Replay, SessionWorld};
use campfire_sim::internals::SimWorldInternals;
use campfire_sim::{Position, SimTick, SimWorld, StableId};
use campfire_stats::{Applier, PlayerModifiers, Stats};
use campfire_test_packages::{Edit, PackageTree, TestMode};
use campfire_units::{
    Body, Dead, Facing, GroundPoint, Life, Owner, StatusTags, Units, UnitsWorld, Variation,
};
use campfire_values::{
    DamageKind, DeathKind, NameId, PackageIndex, Relations, TagSet, Team, UnitType,
};

/// The units of the type `name` that player `player_slot` owns, by stable id.
fn owned(world: &World, name: &str, player_slot: u32) -> Vec<StableId> {
    let typed: UnitType = Units::type_named(world, name).unwrap();
    let owned = MatchUnits::of(world).owned(typed, player_slot);
    owned.map(|(id, _)| id).collect()
}

/// The session of a skirmish whose slots `plan` opens, each of the faction `base`, its center
/// and its dozer at its own start.
fn session(plan: [PlayerSlotPlan; 3]) -> FixedSession {
    unpicked(plan)
        .each_picked("faction", "base")
        .each_picked_in_order("start_place")
}

/// The session of a skirmish whose slots `plan` opens, of no faction and no start picked.
fn unpicked(plan: [PlayerSlotPlan; 3]) -> FixedSession {
    let packages = TestMode::Skirmish.packages();
    FixedSession::planned(packages, plan)
}

/// A skirmish whose slots `plan` opens, after its start's tick.
fn skirmish(plan: [PlayerSlotPlan; 3]) -> FixedMatch {
    session(plan).start()
}

/// The money of player `player_slot`, the skirmish's one resource.
fn money(world: &World, player_slot: u32) -> i64 {
    let units = MatchUnits::of(world);
    units.amount(player_slot, units.resource("money").unwrap())
}

/// The one unit of the type `name` that player `player_slot` owns.
fn one(fixed: &FixedMatch, name: &str, player_slot: u32) -> StableId {
    let [unit] = owned(fixed.game(), name, player_slot)[..] else {
        panic!("player {player_slot}'s {name}");
    };
    unit
}

/// Deals each of `centers` its whole life, 10, and runs a tick.
fn destroy(fixed: &mut FixedMatch, centers: &[StableId]) {
    for &center in centers {
        Combat::damage(
            fixed.game_mut(),
            None,
            center,
            10,
            DamageCause::Effect {
                death: DeathKind::FIRST,
                allegiance: None,
            },
        );
    }
    fixed.step();
}

/// Whether the match ended.
fn is_ended(world: &World) -> bool {
    world
        .match_entity()
        .is_some_and(|entity| world.entity(entity).contains::<MatchEnd>())
}

/// Whether the script holds player `player_slot` out of play.
fn held_out(world: &World, player_slot: u32) -> bool {
    let player = world.player_entity(PlayerSlot::new(player_slot)).unwrap();
    world.entity(player).contains::<HeldOut>()
}

#[test]
fn a_skirmish_starts_each_held_slot_and_ends_as_the_last_team_with_a_building_stands() {
    // With slots 2 and 3 open, player 1 alone starts: its center at its start, (−10, 0), turned
    // to its faction's 90°, and its dozer on the inner ring of its rally, 2 m along +z, 1 m off at
    // the angle the search drew, as the center, of no body, leaves it room there; its square
    // distance 1 to the bits a sine and a cosine round.
    let fixed = skirmish([
        PlayerSlotPlan::Player,
        PlayerSlotPlan::Open,
        PlayerSlotPlan::Open,
    ]);
    let world = fixed.game();
    let center = MatchUnits::of(world).unit(one(&fixed, "center", 0));
    assert_eq!(
        center.get::<Position>().map(|position| position.get()),
        Some(Vec3::new(Num::int(-10), Num::ZERO, Num::ZERO))
    );
    assert_eq!(
        center.get::<Facing>().map(|facing| facing.degrees()),
        Some(Num::int(90))
    );
    let dozer = MatchUnits::of(world).unit(one(&fixed, "dozer", 0));
    let dozer = dozer.get::<Position>().unwrap().get();
    let rally = Vec3::new(Num::int(-10), Num::ZERO, Num::int(2));
    let off = dozer - rally;
    let square = off.x * off.x + off.z * off.z;
    assert!((square - Num::ONE).abs() <= Num::from_bits(4), "{dozer:?}");
    assert_eq!(off.y, Num::ZERO);
    for slot in [1, 2] {
        assert!(owned(world, "center", slot).is_empty() && owned(world, "dozer", slot).is_empty());
    }

    // With bots in slots 2 and 3, all start. The second's center takes 10 damage, its whole
    // life, in tick 0: it dies as the tick's deaths find it, and the mode, which hears it then,
    // holds that bot out of play and takes its dozer's life whole; two teams hold a building
    // that counts, so the match goes on, and the center stays dead until its decay. The dozer
    // dies in the next tick's deaths. The third's dozer rides, out of the world, so its life
    // goes too, but no death finds it while it rides (04-capabilities/interaction.md, A rider dies
    // as it comes out).
    let mut fixed = skirmish([
        PlayerSlotPlan::Player,
        PlayerSlotPlan::Bot,
        PlayerSlotPlan::Bot,
    ]);
    let center = one(&fixed, "center", 1);
    let dozer = one(&fixed, "dozer", 1);
    let rider = one(&fixed, "dozer", 2);
    fixed.game_mut().insert_parts(rider, Disabled);
    destroy(&mut fixed, &[center]);
    let world = fixed.game();
    assert!(MatchUnits::of(world).unit(center).contains::<Dead>());
    let dozer_life = MatchUnits::of(world).unit(dozer).get::<Life>();
    assert_eq!(dozer_life.map(|life| life.is_empty()), Some(true));
    assert!(held_out(world, 1) && !held_out(world, 0) && !held_out(world, 2));
    assert!(!is_ended(world));
    fixed.step();
    assert!(MatchUnits::of(fixed.game()).unit(dozer).contains::<Dead>());
    // The third's center dies alike, and the match ends, player 1's team, the first, the
    // winner. The match runs no stage after it ends, so the center stays dead and that bot's
    // dozer, which rides, does not die, its life gone.
    let center = one(&fixed, "center", 2);
    let dozer = rider;
    destroy(&mut fixed, &[center]);
    let world = fixed.game();
    assert!(MatchUnits::of(world).unit(center).contains::<Dead>());
    assert!(!MatchUnits::of(world).unit(dozer).contains::<Dead>());
    let dozer_life = MatchUnits::of(world).unit(dozer).get::<Life>();
    assert_eq!(dozer_life.map(|life| life.is_empty()), Some(true));
    assert!(is_ended(world));
    assert_eq!(fixed.end().outcome, Outcome::Won { team: 0 });

    // Of the last two centers dying in one tick, no team holds a building that counts: a draw.
    let mut fixed = skirmish([
        PlayerSlotPlan::Player,
        PlayerSlotPlan::Bot,
        PlayerSlotPlan::Open,
    ]);
    let centers = [one(&fixed, "center", 0), one(&fixed, "center", 1)];
    destroy(&mut fixed, &centers);
    assert_eq!(fixed.end().outcome, Outcome::Draw);

    // The host puts players 1 and 2 on `player_2`, and player 3 fills the first team with room,
    // `player_1`. The allies play one team, so they see as one; player 3's center dying leaves
    // their team alone, and it wins, the second, though the first ally to stand is player 1
    // (08-sessions.md, A player slot's team is the host's pick).
    let teams = ["0=player_2", "1=player_2"].map(|team| team.parse().unwrap());
    let mut fixed = session([
        PlayerSlotPlan::Player,
        PlayerSlotPlan::Bot,
        PlayerSlotPlan::Bot,
    ])
    .teamed(&teams)
    .start();
    let world = fixed.game();
    let [first, second, third] =
        [0, 1, 2].map(|player_slot| world.team_of(PlayerSlot::new(player_slot)).unwrap());
    assert_eq!([first, second, third].map(Team::get), [1, 1, 0]);
    let at = world.match_entity().unwrap();
    let relations = world.get::<Relations>(at).unwrap();
    assert!(relations.see_as_one(first, second));
    assert!(!relations.see_as_one(first, third));
    let center = one(&fixed, "center", 2);
    destroy(&mut fixed, &[center]);
    assert!(held_out(fixed.game(), 2) && !held_out(fixed.game(), 0));
    assert_eq!(fixed.end().outcome, Outcome::Won { team: 1 });
}

/// A player whose last building that counts goes with no death, as a site cancelled goes, is out
/// of play as the tick's count finds it holds none, and two teams still hold one; one whose last
/// one passes to another player is out alike, and the match ends, the taker's team the winner.
#[test]
fn a_player_whose_last_building_goes_or_changes_hands_is_out() {
    let mut fixed = skirmish([
        PlayerSlotPlan::Player,
        PlayerSlotPlan::Bot,
        PlayerSlotPlan::Bot,
    ]);
    let center = one(&fixed, "center", 1);
    let world = fixed.game_mut();
    let entity = world.unit_entity(center);
    world.despawn(entity);
    fixed.step();
    let world = fixed.game();
    assert!(held_out(world, 1) && !held_out(world, 0) && !held_out(world, 2));
    assert!(!is_ended(world));

    let center = one(&fixed, "center", 2);
    let world = fixed.game_mut();
    let team = world.team_of(PlayerSlot::new(0)).unwrap();
    let entity = world.unit_entity(center);
    world
        .entity_mut(entity)
        .insert((Owner::new(PlayerSlot::new(0)), team));
    fixed.step();
    assert!(held_out(fixed.game(), 2));
    assert_eq!(fixed.end().outcome, Outcome::Won { team: 0 });
}

#[test]
fn a_slot_starts_as_its_hosts_pick_and_one_of_no_pick_draws_its_faction_and_keeps_it() {
    // Player 1 picked the outpost, its center alone; the bots of slots 2 and 3 picked nothing,
    // each draws a faction, which counts as its pick, and starts as it; and each slot draws a
    // color no other holds, one slot's each.
    let plan = [
        PlayerSlotPlan::Player,
        PlayerSlotPlan::Bot,
        PlayerSlotPlan::Bot,
    ];
    let outpost: PlayerSlotPick = "0:faction=outpost".parse().unwrap();
    let fixed = unpicked(plan).player_slot_picked(&[outpost]).start();
    let world = fixed.game();
    // Each player slot's row holds its color, its faction, then its rank and its start, which
    // none picked, and its start place.
    let chosen = world.resource::<Choices>().offers();
    let faction = |player_slot: usize| chosen[5 * player_slot + 1];
    assert_eq!(chosen[1..4], [Some(Offer::new(1)), None, None]);
    let mut colors = [0, 5, 10].map(|at| chosen[at].unwrap());
    colors.sort_unstable();
    assert_eq!(colors, [0, 1, 2].map(Offer::new));
    // Every client holds what each slot picked or drew of each choice, a byte a choice.
    let held = world.get::<MatchPicks>(world.match_entity().unwrap());
    let places = chosen.iter().map(|offer| {
        offer.map_or(PlayerSlotPicks::NONE, |offer| {
            u8::try_from(offer.index()).unwrap()
        })
    });
    assert_eq!(held, Some(&MatchPicks::of_places(places.collect())));
    assert_eq!(held.unwrap().places()[1..3], [1, PlayerSlotPicks::NONE]);
    assert_eq!(owned(world, "center", 0).len(), 1);
    assert!(owned(world, "dozer", 0).is_empty());
    // Each player holds the modifier of the faction it picked or drew, and not the other's
    // (09-zero-hour.md, A faction is a player modifier).
    let modifier = |name| Stats::modifier(world, PackageIndex::MODE, name).unwrap();
    let factions = ["faction_base", "faction_outpost"].map(modifier);
    let holds = |player_slot| {
        let player = world.player_entity(PlayerSlot::new(player_slot)).unwrap();
        let held = world.get::<PlayerModifiers>(player).unwrap();
        factions.map(|faction| held.holds(faction))
    };
    assert_eq!(holds(0), [false, true]);
    for player_slot in [1, 2] {
        let base = match faction(player_slot) {
            Some(offer) if offer == Offer::new(0) => true,
            Some(offer) if offer == Offer::new(1) => false,
            other => panic!("slot {player_slot} drew {other:?}"),
        };
        let player_slot = u32::try_from(player_slot).unwrap();
        assert_eq!(holds(player_slot), [base, !base], "slot {player_slot}");
        assert_eq!(owned(world, "center", player_slot).len(), 1);
        assert_eq!(
            owned(world, "dozer", player_slot).len(),
            usize::from(base),
            "slot {player_slot}"
        );
    }
}

#[test]
fn a_slot_of_no_start_picked_draws_one_apart_from_its_enemies_and_beside_its_allies() {
    // The field's starts: (−10, 0), (10, 0) and (0, 10), 20 apart and 14.1 from the third to each.
    let starts = [(-10, 0), (10, 0), (0, 10)];
    let placed = |packages, picks: &[&str], teams: &[&str]| {
        let bots = [PlayerSlotPlan::Bot; 3];
        let picks: Vec<PlayerSlotPick> = picks.iter().map(|pick| pick.parse().unwrap()).collect();
        let teams: Vec<TeamPick> = teams.iter().map(|team| team.parse().unwrap()).collect();
        let fixed = FixedSession::planned(packages, bots)
            .each_picked("faction", "outpost")
            .player_slot_picked(&picks)
            .teamed(&teams)
            .start();
        let world = fixed.game();
        let chosen = world.resource::<Choices>().offers();
        [0, 1, 2].map(|slot: usize| {
            let center = one(&fixed, "center", u32::try_from(slot).unwrap());
            let at = MatchUnits::of(world)
                .unit(center)
                .get::<Position>()
                .unwrap()
                .get();
            let start = |&(x, z): &(i32, i32)| {
                at == Vec3::new(Num::int(x.into()), Num::ZERO, Num::int(z.into()))
            };
            let place = starts.iter().position(start).unwrap();
            // What was drawn counts as the slot's pick.
            let drawn = Offer::new(place);
            assert_eq!(chosen[5 * slot + 4], Some(drawn));
            place
        })
    };
    let skirmish = || TestMode::Skirmish.packages();
    // Each where its host put it.
    let picks = [
        "0:start_place=place_3",
        "1:start_place=place_1",
        "2:start_place=place_2",
    ];
    assert_eq!(placed(skirmish(), &picks, &[]), [2, 0, 1]);
    // The second start picked, the first enemy takes the one 20 off, and the next what is left;
    // of the third picked, both others stand as far, so the first enemy takes the first of them.
    assert_eq!(
        placed(skirmish(), &["0:start_place=place_2"], &[]),
        [1, 0, 2]
    );
    assert_eq!(
        placed(skirmish(), &["2:start_place=place_3"], &[]),
        [0, 1, 2]
    );
    // Of none picked, the first slot draws any; the second, its enemy, takes the farthest, or,
    // its ally, the nearest.
    let [first, second, _] = placed(skirmish(), &[], &[]);
    assert_eq!(second, [1, 0, 0][first]);
    let allies = ["0=player_1", "1=player_1", "2=player_2"];
    let [first, second, _] = placed(skirmish(), &[], &allies);
    assert_eq!(second, [2, 2, 0][first]);
    // On a map of no third start, a slot that picked it is drawn one, and a slot past the map's
    // starts has none.
    let mut tree = PackageTree::of(TestMode::Skirmish);
    tree.edit(
        "test/engine/modes/skirmish/map/field/map.toml",
        Edit::Replace(
            "name = \"Player_3_Start\", place = 2",
            "name = \"Player_3_Start\"",
        ),
    );
    let picks: PlayerSlotPick = "0:start_place=place_3".parse().unwrap();
    let fixed = FixedSession::planned(tree.load().unwrap(), [PlayerSlotPlan::Bot; 3])
        .each_picked("faction", "outpost")
        .player_slot_picked(&[picks])
        .start();
    let centers = [0, 1, 2].map(|slot| owned(fixed.game(), "center", slot).len());
    assert_eq!(centers, [1, 1, 0]);
}

#[test]
fn a_player_slot_that_picks_a_base_start_gets_its_factions_base_beside_its_start() {
    // Player 1 picked the start `base`: beside its center and dozer, its faction's base, a second
    // center and `base_count` dozers, 2; the bot of slot 2 picked none, and starts as standard
    // (09-zero-hour.md, A player slot picks its start; 09-zero-hour.md, A base start). The bot
    // picked the rank `rank_2`, and starts at the track's level 2, its experience 100; player 1
    // picked none, and starts at level 1 (09-zero-hour.md, A player slot picks its rank).
    let plan = [
        PlayerSlotPlan::Player,
        PlayerSlotPlan::Bot,
        PlayerSlotPlan::Open,
    ];
    let picks = [
        "0:faction=base",
        "1:faction=base",
        "2:faction=base",
        "0:start=base",
        "1:rank=rank_2",
    ]
    .map(|pick| pick.parse::<PlayerSlotPick>().unwrap());
    let fixed = unpicked(plan).player_slot_picked(&picks).start();
    let world = fixed.game();
    let counts = |player_slot| {
        [
            owned(world, "center", player_slot).len(),
            owned(world, "dozer", player_slot).len(),
        ]
    };
    assert_eq!(counts(0), [2, 3]);
    assert_eq!(counts(1), [1, 1]);
    let rank = |player_slot| {
        let player = world.player_entity(PlayerSlot::new(player_slot)).unwrap();
        let experience = world.get::<PlayerExperience>(player).unwrap();
        let rank = experience.get().iter().next().unwrap();
        (rank.xp, rank.level.get())
    };
    assert_eq!([rank(0), rank(1)], [(Num::ZERO, 1), (Num::int(100), 2)]);
}

#[test]
fn every_player_starts_with_the_money_the_host_picked_and_a_replay_plays_with_it() {
    // Of no pick, each held slot starts with the option's default, 100; of the pick of its
    // second value, with 5,000, as the terms record it; an open player slot starts with it too, as
    // the script gives each slot its money.
    let plan = [
        PlayerSlotPlan::Player,
        PlayerSlotPlan::Bot,
        PlayerSlotPlan::Open,
    ];
    let fixed = skirmish(plan);
    assert_eq!([0, 1, 2].map(|slot| money(fixed.game(), slot)), [100; 3]);
    let picked = session(plan).picked(&[1, 0, 1]);
    assert_eq!(picked.terms().options, [1, 0, 1]);
    let mut fixed = picked.start();
    assert_eq!([0, 1, 2].map(|slot| money(fixed.game(), slot)), [5000; 3]);
    // The published log replays to the same money, its session of the terms' pick.
    fixed.end();
    let mut bytes = Vec::new();
    fixed.game().session().log().encode(&mut bytes);
    let packages = TestMode::Skirmish.packages();
    let mut replay = Replay::of(SessionLog::decode(&bytes).unwrap(), &packages).unwrap();
    replay.run().unwrap();
    assert_eq!(money(replay.game(), 0), 5000);
}

#[test]
fn a_kill_pays_its_killers_player_its_share_of_the_victims_cost_rounded_up() {
    // The center costs 1,001 money, and the start raises player 1's share to a quarter: its
    // dozer's kill of the second's center pays it 250.25 rounded up, 251; a share of none, the
    // rules' start, pays nothing.
    let mut tree = PackageTree::of(TestMode::Skirmish);
    tree.edit(
        "test/engine/modes/skirmish/data/units.toml",
        Edit::Replace(
            "combat = { on_death = \"despawn\" }",
            "combat = { on_death = \"despawn\" }\nbounty = { resource = \"money\", cost = 1001 }",
        ),
    );
    tree.edit(
        "zero-hour/scripts/mode.rhai",
        Edit::Replace(
            "fn on_match_start(ctx) {\n",
            "fn on_match_start(ctx) {\n    ctx.set_bounty_share(ctx.players[0], \"0.25\");\n",
        ),
    );
    let plan = [
        PlayerSlotPlan::Player,
        PlayerSlotPlan::Bot,
        PlayerSlotPlan::Bot,
    ];
    let mut fixed = FixedSession::planned(tree.load().unwrap(), plan)
        .each_picked("faction", "base")
        .start();
    let dozer = one(&fixed, "dozer", 0);
    let center = one(&fixed, "center", 1);
    Combat::damage(
        fixed.game_mut(),
        Some(dozer),
        center,
        10,
        DamageCause::Effect {
            death: DeathKind::FIRST,
            allegiance: None,
        },
    );
    fixed.step();
    let moneys = |fixed: &FixedMatch| [0, 1, 2].map(|slot| money(fixed.game(), slot));
    assert_eq!(moneys(&fixed), [100 + 251, 100, 100]);
    // The third's dozer kills the first's center: its share of none pays nothing.
    let dozer = one(&fixed, "dozer", 2);
    let center = one(&fixed, "center", 0);
    Combat::damage(
        fixed.game_mut(),
        Some(dozer),
        center,
        10,
        DamageCause::Effect {
            death: DeathKind::FIRST,
            allegiance: None,
        },
    );
    fixed.step();
    assert_eq!(moneys(&fixed), [351, 100, 100]);
}

#[test]
fn a_raised_bounty_share_pays_a_kill_and_a_lower_raise_keeps_it() {
    // Player 0's dozer takes the modifier `tenth`, whose start raises its player's share to a
    // tenth: its kill of the second's center, of 1,001, pays 100.1 rounded up, 101. It then takes
    // `quarter`, a quarter, and `tenth` again, which leaves the quarter: its kill of the third's
    // center pays 250.25 rounded up, 251.
    let mut tree = PackageTree::of(TestMode::Skirmish);
    let raise = |name: &str, share: &str| {
        format!(
            "\n[modifiers.{name}]\nstart_action = \"{name}\"\n\n[actions.{name}]\n\
             kind = \"start\"\ntargeting = \"all\"\n\n[[actions.{name}.on_resolve]]\n\
             bounty_share = {{ share = \"{share}\" }}\n"
        )
    };
    let units = "test/engine/modes/skirmish/data/units.toml";
    tree.edit(
        units,
        Edit::Replace(
            "combat = { on_death = \"despawn\" }",
            "combat = { on_death = \"despawn\" }\nbounty = { resource = \"money\", cost = 1001 }",
        ),
    );
    let mode = "test/engine/modes/skirmish/data/mode.toml";
    tree.edit(mode, Edit::Append(&raise("tenth", "0.1")));
    tree.edit(mode, Edit::Append(&raise("quarter", "0.25")));
    let plan = [
        PlayerSlotPlan::Player,
        PlayerSlotPlan::Bot,
        PlayerSlotPlan::Bot,
    ];
    let mut fixed = FixedSession::planned(tree.load().unwrap(), plan)
        .each_picked("faction", "base")
        .start();
    let dozer = one(&fixed, "dozer", 0);
    let give = |fixed: &mut FixedMatch, name: &str| {
        let modifier = Stats::modifier(fixed.game(), PackageIndex::MODE, name).unwrap();
        Stats::give_modifier(fixed.game_mut(), dozer, modifier, Applier::MODE);
        fixed.step();
    };
    let kill = |fixed: &mut FixedMatch, player_slot: u32| {
        let center = one(fixed, "center", player_slot);
        Combat::damage(
            fixed.game_mut(),
            Some(dozer),
            center,
            10,
            DamageCause::Effect {
                death: DeathKind::FIRST,
                allegiance: None,
            },
        );
        fixed.step();
        money(fixed.game(), 0)
    };
    give(&mut fixed, "tenth");
    assert_eq!(kill(&mut fixed, 1), 100 + 101);
    give(&mut fixed, "quarter");
    give(&mut fixed, "tenth");
    assert_eq!(kill(&mut fixed, 2), 100 + 101 + 251);
}

/// A kill of a site, a building under construction, pays no bounty under Zero Hour's rules, whose
/// `[bounty]` selects victims of no `constructing` tag at their death, as the original's
/// `Player::doBountyForKill` pays none for one; the same kill pays its share with no victim filter.
#[test]
fn a_kill_of_a_site_under_construction_pays_no_bounty_by_the_victim_filter() {
    let money_after_a_site_kill = |filtered: bool| {
        let mut tree = PackageTree::of(TestMode::Skirmish);
        tree.edit(
            "test/engine/modes/skirmish/data/units.toml",
            Edit::Replace(
                "combat = { on_death = \"despawn\" }",
                "combat = { on_death = \"despawn\" }\nbounty = { resource = \"money\", cost = 1001 }",
            ),
        );
        tree.edit(
            "zero-hour/scripts/mode.rhai",
            Edit::Replace(
                "fn on_match_start(ctx) {\n",
                "fn on_match_start(ctx) {\n    ctx.set_bounty_share(ctx.players[0], \"0.25\");\n",
            ),
        );
        if !filtered {
            tree.edit("zero-hour/data/rules.toml", Edit::Remove("bounty.victim"));
        }
        let plan = [
            PlayerSlotPlan::Player,
            PlayerSlotPlan::Bot,
            PlayerSlotPlan::Bot,
        ];
        let mut fixed = FixedSession::planned(tree.load().unwrap(), plan)
            .each_picked("faction", "base")
            .start();
        let dozer = one(&fixed, "dozer", 0);
        let center = one(&fixed, "center", 1);
        let site = StatusTags::from([Production::CONSTRUCTING]);
        fixed.game_mut().insert_parts(center, site);
        fixed.step();
        Combat::damage(
            fixed.game_mut(),
            Some(dozer),
            center,
            10,
            DamageCause::Effect {
                death: DeathKind::FIRST,
                allegiance: None,
            },
        );
        fixed.step();
        money(fixed.game(), 0)
    };
    // Each player starts with 100; with no filter the site pays a quarter of 1,001, rounded up.
    assert_eq!(money_after_a_site_kill(true), 100);
    assert_eq!(money_after_a_site_kill(false), 100 + 251);
}

#[test]
fn a_dozer_of_variations_spawns_as_its_draw_by_every_start_and_counts_as_its_type() {
    // The skirmish's dozer with three variations, circles of 0.25, 0.5 and 0.75 m: each slot's
    // start spawns a dozer, and slot 1's base start two more, by the mode's script; each dozer
    // holds the variation its spawn drew and that variation's body, and every count of the type
    // finds it. A neutral dozer the map places of the third variation spawns as it
    // (04-capabilities/00-overview.md, A placement may give its variation).
    let mut tree = PackageTree::of(TestMode::Skirmish);
    let varied = "[units.dozer]\nvariations = [{ collision = { radius = \"0.25\" } }, \
                  { collision = { radius = \"0.5\" } }, { collision = { radius = \"0.75\" } }]\n";
    tree.edit(
        "test/engine/modes/skirmish/data/units.toml",
        Edit::Replace("[units.dozer]\n", varied),
    );
    let placed = "[[units]]\nunit_type = \"dozer\"\nteam = \"neutral\"\nposition = [18, -18]\n\
                  variation = 2\n\n[[markers]]\nname = \"w1\"";
    tree.edit(
        "test/engine/modes/skirmish/map/field/map.toml",
        Edit::Replace("[[markers]]\nname = \"w1\"", placed),
    );
    let plan = [
        PlayerSlotPlan::Player,
        PlayerSlotPlan::Bot,
        PlayerSlotPlan::Bot,
    ];
    let picks = [
        "0:faction=base",
        "1:faction=base",
        "2:faction=base",
        "0:start=base",
    ]
    .map(|pick| pick.parse::<PlayerSlotPick>().unwrap());
    let fixed = FixedSession::planned(tree.packages(), plan)
        .player_slot_picked(&picks)
        .start();
    let world = fixed.game();
    let counts = [0, 1, 2].map(|player_slot| owned(world, "dozer", player_slot).len());
    assert_eq!(counts, [3, 1, 1]);
    let units = MatchUnits::of(world);
    for player_slot in 0..3 {
        for dozer in owned(world, "dozer", player_slot) {
            let unit = units.unit(dozer);
            let variation = unit
                .get::<Variation>()
                .expect("a dozer of variations")
                .get();
            let radius = Num::int(i64::from(variation) + 1) / 4;
            let body = unit.get::<Body>().unwrap();
            assert_eq!(body.shape().bound(), radius, "{dozer:?}");
        }
    }
    let neutral = units.unit(units.spawned_at((18, 0, -18)));
    assert_eq!(neutral.get::<Variation>(), Some(&Variation::new(2)));
    let body = neutral.get::<Body>().unwrap();
    assert_eq!(body.shape().bound(), Num::int(3) / 4);
}

/// A projectile type's life, armor and death come from its data as a standing type's do, so a
/// projectile of life spawns with it (04-capabilities/actions.md, A projectile type may have
/// life): a shell of a life of 3, plated against half of explosion, the rules' first damage kind,
/// that despawns at its death.
#[test]
fn a_projectile_type_takes_its_life_armor_and_death_from_its_data() {
    let mut tree = PackageTree::of(TestMode::Skirmish);
    tree.edit(
        "test/engine/modes/skirmish/data/units.toml",
        Edit::Replace(
            "[units.dozer]",
            "[units.shell]\nprojectile = { speed = \"12\", homing = true }\npools = [\"life\"]\n\
             stats = { life = { base = 3 } }\n\
             combat = { on_death = \"despawn\", armor = \"plated\" }\n\n[units.dozer]",
        ),
    );
    tree.edit(
        "test/engine/modes/skirmish/data/mode.toml",
        Edit::Set("combat.armors.plated", "{ explosion = \"0.5\" }"),
    );
    tree.edit(
        "test/engine/modes/skirmish/manifest.toml",
        Edit::Replace("\"interaction\"]", "\"interaction\", \"projectiles\"]"),
    );
    let fixed = FixedSession::planned(tree.load().unwrap(), [PlayerSlotPlan::Player; 3])
        .each_picked("faction", "base")
        .start();
    let world = fixed.game();
    let shell = Units::type_named(world, "shell").unwrap();
    let lives = world.resource::<ById<UnitType, Life>>();
    assert_eq!(lives.get(shell), Some(&Life::full(Num::int(3))));
    let deaths = world.resource::<ById<UnitType, OnDeath>>();
    assert_eq!(deaths.get(shell), Some(&OnDeath::Despawn));
    let armor = world.resource::<ArmorBook>().of(shell, TagSet::default());
    let explosion = DamageKind::new(0);
    assert_eq!(
        armor.map(|armor| armor.take(explosion, Num::int(10))),
        Some(Num::int(5))
    );
}

#[test]
fn a_script_bars_a_player_from_making_the_units_a_filter_selects_and_cancels_their_trains() {
    // A center trains a dozer for 10 money of its player's 100. The start bars player 0 from
    // making what counts for victory, which no action makes, and player 1, twice, from making what
    // does not; the input `stop` bars its player from the latter too and cancels its trains of
    // it, and `go` allows its player them again.
    let mut tree = PackageTree::of(TestMode::Skirmish);
    tree.edit(
        "test/engine/modes/skirmish/data/units.toml",
        Edit::Replace(
            "stats = { life = { base = 10 } }",
            "stats = { life = { base = 10 } }\nproduction = { queue = 1, exit = [\"0\", \"5\"] }\n\
             slots = { command = [\"train_dozer\"] }",
        ),
    );
    tree.edit(
        "test/engine/modes/skirmish/data/units.toml",
        Edit::Set("units.dozer.stats.move_speed", "{ base = 1 }"),
    );
    tree.edit(
        "test/engine/modes/skirmish/data/mode.toml",
        Edit::Append(
            "[actions.train_dozer]\nname = \"mode-name\"\nkind = \"train\"\ntargeting = \"none\"\n\
             unit_type = \"dozer\"\nwindup_ms = 10000\ncost = { money = 10 }\n",
        ),
    );
    tree.edit(
        "zero-hour/scripts/mode.rhai",
        Edit::Replace(
            "fn on_match_start(ctx) {\n",
            "fn on_match_start(ctx) {\n\
             ctx.bar_making(ctx.players[0], \"all:counts_for_victory\");\n\
             ctx.bar_making(ctx.players[1], \"all:!counts_for_victory\");\n\
             ctx.bar_making(ctx.players[1], \"all:!counts_for_victory\");\n",
        ),
    );
    tree.edit(
        "zero-hour/data/rules.toml",
        Edit::Replace(
            "give = \"int\"\n",
            "give = \"int\"\nstop = \"int\"\ngo = \"int\"\n",
        ),
    );
    tree.edit(
        "zero-hour/scripts/mode.rhai",
        Edit::Replace(
            "fn on_input(ctx, player, name, value) {\n",
            "fn on_input(ctx, player, name, value) {\n\
             if name == \"stop\" {\n\
             ctx.bar_making(player, \"all:!counts_for_victory\");\n\
             ctx.cancel_trains(player, \"all:!counts_for_victory\");\n\
             }\n\
             if name == \"go\" { ctx.allow_making(player, \"all:!counts_for_victory\"); }\n",
        ),
    );
    let packages = tree.load().unwrap();
    let mut target = MatchBuild::test_target(&packages, 3);
    let plan = [
        PlayerSlotPlan::Player,
        PlayerSlotPlan::Player,
        PlayerSlotPlan::Bot,
    ];
    let mut fixed = FixedSession::planned(packages, plan)
        .each_picked("faction", "base")
        .start();
    let train = OrdersDirective::Slot {
        slot: 0,
        target: ActionTarget::None,
    };
    let centers = [0, 1].map(|player| one(&fixed, "center", player));
    for (player, center) in (0..).zip(centers) {
        let tick = fixed.game().resource::<SimTick>().start();
        let _ = fixed.send(player, tick, &Order::payload(&[Order::one(center, train)]));
    }
    fixed.step();
    let barred = |game: &World| {
        let center = Units::type_named(game, "center").unwrap();
        let train = Actions::named(game, PackageIndex::MODE, "train_dozer").unwrap();
        [0, 1].map(|slot| {
            let player = game.player_entity(PlayerSlot::new(slot)).unwrap();
            let bars = game.get::<PlayerBars>(player).unwrap();
            bars.bars(center, BarredOrder::Action(train))
        })
    };
    let held = |fixed: &FixedMatch| {
        let game = fixed.game();
        centers.map(|center| {
            let center = game.entity_of(center).unwrap();
            game.get::<TrainQueue>(center).unwrap().entries().len()
        })
    };
    // Player 0's train joins its queue for 10 money; player 1's is barred.
    let units = fixed.game().resource::<DroppedOrders<OrderDropCause>>();
    let dropped: Vec<_> = units
        .iter()
        .map(|drop| (drop.player_slot.index(), drop.cause))
        .collect();
    assert_eq!(dropped, [(1, OrderDropCause::Barred)]);
    assert_eq!(barred(fixed.game()), [false, true]);
    assert_eq!(held(&fixed), [1, 0]);
    assert_eq!([0, 1].map(|player| money(fixed.game(), player)), [90, 100]);
    // Player 0's stop bars it and gives back its train's 10; player 1's go allows it.
    let input = |name| {
        ModeInput::payload(&[ModeInput {
            name,
            value: InputValue::Int(0),
        }])
    };
    let tick = fixed.game().resource::<SimTick>().start();
    let _ = fixed.send(0, tick, &input("stop"));
    let _ = fixed.send(1, tick, &input("go"));
    fixed.step();
    assert_eq!(barred(fixed.game()), [true, false]);
    assert_eq!(held(&fixed), [0, 0]);
    assert_eq!([0, 1].map(|player| money(fixed.game(), player)), [100, 100]);
    // A save and a restore keep each player's bars.
    let mut snapshot = Vec::new();
    fixed.game().snapshot(&mut snapshot);
    target.restore_in_place(&snapshot).unwrap();
    assert_eq!(barred(&target), [true, false]);
}

#[test]
fn a_script_bars_a_player_from_orders_of_a_type_and_allows_them_again() {
    // Every player is barred from a center's train as its type says, and the start allows player
    // 0 it, bars it a sale and allows it again, and bars player 1 a center's sale and a dozer's
    // guard and attack-move.
    let mut tree = PackageTree::of(TestMode::Skirmish);
    tree.edit(
        "test/engine/modes/skirmish/data/units.toml",
        Edit::Replace(
            "stats = { life = { base = 10 } }",
            "stats = { life = { base = 10 } }\nproduction = { queue = 1, exit = [\"0\", \"5\"] }\n\
             sell = { refund = {}, time_ms = 1000 }\nslots = { command = [\"train_dozer\"] }\n\
             barred = [\"train_dozer\"]",
        ),
    );
    // Only a unit that walks is trained, guards and attack-moves.
    tree.edit(
        "test/engine/modes/skirmish/data/units.toml",
        Edit::Set("units.dozer.stats.move_speed", "{ base = 1 }"),
    );
    tree.edit(
        "test/engine/modes/skirmish/data/mode.toml",
        Edit::Append(
            "[actions.train_dozer]\nname = \"mode-name\"\nkind = \"train\"\ntargeting = \"none\"\n\
             unit_type = \"dozer\"\nwindup_ms = 10000\n",
        ),
    );
    tree.edit(
        "zero-hour/scripts/mode.rhai",
        Edit::Replace(
            "fn on_match_start(ctx) {\n",
            "fn on_match_start(ctx) {\n\
             ctx.allow_action(ctx.players[0], \"center\", \"train_dozer\");\n\
             ctx.bar_command(ctx.players[0], \"center\", UnitCommand::Sell);\n\
             ctx.allow_command(ctx.players[0], \"center\", UnitCommand::Sell);\n\
             ctx.bar_command(ctx.players[1], \"center\", UnitCommand::Sell);\n\
             ctx.bar_command(ctx.players[1], \"dozer\", UnitCommand::Guard);\n\
             ctx.bar_command(ctx.players[1], \"dozer\", UnitCommand::AttackMove);\n",
        ),
    );
    let packages = tree.load().unwrap();
    let mut target = MatchBuild::test_target(&packages, 3);
    let plan = [
        PlayerSlotPlan::Player,
        PlayerSlotPlan::Player,
        PlayerSlotPlan::Bot,
    ];
    let mut fixed = FixedSession::planned(packages, plan)
        .each_picked("faction", "base")
        .start();
    let to = GroundPoint {
        x: Num::ZERO,
        z: Num::ZERO,
    };
    let train = OrdersDirective::Slot {
        slot: 0,
        target: ActionTarget::None,
    };
    let targets = GuardTargets::All;
    for player in [0, 1] {
        let (center, dozer) = (one(&fixed, "center", player), one(&fixed, "dozer", player));
        let orders = [
            Order::one(center, train),
            Order::one(center, ProductionDirective::Sell),
            Order::one(dozer, OrdersDirective::Guard { at: to, targets }),
            Order::one(dozer, OrdersDirective::AttackMove { to }),
        ];
        let tick = fixed.game().resource::<SimTick>().start();
        let _ = fixed.send(player, tick, &Order::payload(&orders));
    }
    fixed.step();
    // Each of player 0's four orders is taken, and each of player 1's is barred.
    let units = fixed.game().resource::<DroppedOrders<OrderDropCause>>();
    let dropped: Vec<_> = units
        .iter()
        .map(|drop| (drop.player_slot.index(), drop.cause))
        .collect();
    assert_eq!(
        dropped,
        [
            (1, OrderDropCause::Barred),
            (1, OrderDropCause::Barred),
            (1, OrderDropCause::Barred),
        ]
    );
    let sales = fixed
        .game()
        .resource::<DroppedOrders<ProductionDropCause>>();
    let dropped: Vec<_> = sales
        .iter()
        .map(|drop| (drop.player_slot.index(), drop.cause))
        .collect();
    assert_eq!(dropped, [(1, ProductionDropCause::Barred)]);
    // Player 2, which the script says nothing of, is barred as the type says, and a save and a
    // restore keep each player's.
    let bars = |game: &World| {
        [0, 1, 2].map(|slot| {
            let player = game.player_entity(PlayerSlot::new(slot)).unwrap();
            let center = Units::type_named(game, "center").unwrap();
            let train = Actions::named(game, PackageIndex::MODE, "train_dozer").unwrap();
            let bars = game.get::<PlayerBars>(player).unwrap();
            let sell = BarredOrder::Command(UnitCommand::Sell);
            [BarredOrder::Action(train), sell].map(|order| bars.bars(center, order))
        })
    };
    let expected = [[false, false], [true, true], [true, false]];
    assert_eq!(bars(fixed.game()), expected);
    let mut snapshot = Vec::new();
    fixed.game().snapshot(&mut snapshot);
    target.restore_in_place(&snapshot).unwrap();
    assert_eq!(bars(&target), expected);
}
