use campfire_client_files::SetupMenu;
use campfire_common::PlayerSlot;
use campfire_host::BotArg;
use clap::Parser;

use super::*;
use crate::command_line::{ClientJob, CommandLine, OwnServerArgs, PlayedServer};

/// The setup of the sample, whose money starts at its second row, 5,000, and whose limit is
/// checked.
fn opened() -> (SetupMenuFields, SetupState) {
    let setup = SetupMenu::sample_fields();
    let state = SetupState::new(&setup, &[Scalar::Int(5000), Scalar::Int(1)]);
    (setup, state)
}

fn starts(state: &SetupState) -> Vec<Option<usize>> {
    state.slots.iter().map(|slot| slot.start).collect()
}

#[test]
fn a_setup_opens_with_one_bot_and_each_option_at_its_default() {
    let (setup, state) = opened();
    // The player's slot and the bot's, `builder`, the second row; the third slot is open.
    let players: Vec<usize> = state.slots.iter().map(|slot| slot.player).collect();
    assert_eq!(players, [0, 1, 0]);
    let held = [0, 1, 2].map(|slot| state.holds(&setup, slot));
    assert_eq!(held, [true, true, false]);
    assert_eq!(state.players(&setup), 2);
    assert_eq!(state.options, [1, 1]);
    // A default no row gives opens at the first.
    let other = SetupState::new(&setup, &[Scalar::Int(7), Scalar::Int(0)]);
    assert_eq!(other.options, [0, 0]);
}

#[test]
fn a_start_passes_from_player_to_player_and_goes_with_its_player_or_its_map() {
    let (setup, mut state) = opened();
    // A free start goes to the first player of none, then to the second.
    state.pass_start(&setup, 2);
    assert_eq!(starts(&state), [Some(2), None, None]);
    state.pass_start(&setup, 0);
    assert_eq!(starts(&state), [Some(2), Some(0), None]);
    // With every player placed, a free one goes to the player's own slot.
    state.pass_start(&setup, 1);
    assert_eq!(starts(&state), [Some(1), Some(0), None]);
    // A picked one goes to the next player, past the last to none: the third slot is open.
    state.pass_start(&setup, 1);
    assert_eq!(starts(&state), [None, Some(1), None]);
    state.pass_start(&setup, 1);
    assert_eq!(starts(&state), [None; 3]);
    // A start freed, a slot left empty and another map each leave their start; the same map
    // keeps them.
    state.pass_start(&setup, 0);
    state.pass_start(&setup, 1);
    state.free_start(0);
    assert_eq!(starts(&state), [None, Some(1), None]);
    state.set_map(0);
    assert_eq!(starts(&state), [None, Some(1), None]);
    state.set_player(&setup, 1, 0);
    assert_eq!(starts(&state), [None; 3]);
    state.pass_start(&setup, 0);
    state.set_map(1);
    assert_eq!(starts(&state), [None; 3]);
    assert_eq!(state.map, 1);
}

#[test]
fn a_slot_takes_no_value_another_holds_of_a_unique_pick_and_leaves_its_picks_as_it_empties() {
    let (setup, mut state) = opened();
    let offered = |state: &SetupState, holders, slot, pick| {
        state
            .offered(&setup, holders, slot, pick)
            .collect::<Vec<_>>()
    };
    // The bot's slot holds `outpost` and `red`: the player's own may share the faction, of a
    // pick many hold, but not the color, of one one slot holds; the bot's own keeps its color.
    state.slots[1].picks = vec![Some(1), Some(1)];
    assert_eq!(offered(&state, PickHolders::Many, 0, 0), [0, 1]);
    assert_eq!(offered(&state, PickHolders::One, 0, 1), [0, 2]);
    assert_eq!(offered(&state, PickHolders::One, 1, 1), [0, 1, 2]);
    // Left empty, the slot leaves its picks, and the color is free again.
    state.set_player(&setup, 1, 0);
    assert_eq!(state.slots[1].picks, [None, None]);
    assert_eq!(offered(&state, PickHolders::One, 0, 1), [0, 1, 2]);
}

#[test]
fn a_setup_plays_as_the_command_line_that_names_what_it_picked() {
    let (setup, mut state) = opened();
    state.slots[0].picks = vec![Some(1), Some(2)];
    state.slots[0].team = Some(0);
    state.slots[1].team = Some(1);
    state.pass_start(&setup, 2);
    state.options = vec![0, 0];
    // The open slot's pick and team are named by no line.
    state.slots[2].picks = vec![Some(0), Some(0)];
    state.slots[2].team = Some(0);
    let shell = ShellArgs {
        mode: "modes/game".into(),
        data: "my data".into(),
    };
    let map = MapName::parse("arena").unwrap();
    let line = state.command_line(&setup, &map, &shell);
    let line = CommandLine::try_parse_from([OsString::from("client")].into_iter().chain(line));
    let Ok(ClientJob::Session(args)) = ClientJob::try_from(line.unwrap()) else {
        panic!("the line starts a session");
    };
    assert_eq!(args.map, Some(map));
    assert_eq!(args.mode, shell.mode);
    let PlayedServer::Local(OwnServerArgs {
        bots,
        options,
        player_slot_picks,
        teams,
        data,
    }) = args.server
    else {
        panic!("the session is local");
    };
    assert_eq!(data, shell.data);
    let bots: Vec<(u32, BotArg)> = (bots.into_iter())
        .map(|bot| (bot.player_slot.get(), bot.bot))
        .collect();
    let builder = DeclaredName::new("builder").unwrap();
    assert_eq!(bots, [(1, BotArg::Mode(builder))]);
    let options: Vec<(&str, Scalar)> = (options.iter())
        .map(|option| (option.name.as_str(), option.value))
        .collect();
    assert_eq!(
        options,
        [("start_money", Scalar::Int(100)), ("limit", Scalar::Int(0))]
    );
    let picks: Vec<(u32, &str, &str)> = (player_slot_picks.iter())
        .map(|pick| {
            let (choice, value) = (pick.choice.as_str(), pick.value.as_str());
            (pick.player_slot.get(), choice, value)
        })
        .collect();
    assert_eq!(
        picks,
        [
            (0, "faction", "outpost"),
            (0, "color", "blue"),
            (0, "start_place", "place_3")
        ]
    );
    let teams: Vec<(u32, &str)> = (teams.iter())
        .map(|pick| (pick.player_slot.get(), pick.team.as_str()))
        .collect();
    assert_eq!(teams, [(0, "player_1"), (1, "player_2")]);
}

#[test]
fn a_hosted_setup_waits_for_a_player_in_each_open_slot_and_a_skirmish_in_none() {
    let (setup, mut state) = opened();
    // Hosting opens every slot but the player's own, each of which the session waits for.
    state.open_to(&setup, SetupPlay::Host);
    let players: Vec<usize> = state.slots.iter().map(|slot| slot.player).collect();
    assert_eq!(players, [0, 0, 0]);
    let held = [0, 1, 2].map(|slot| state.holds(&setup, slot));
    assert_eq!(held, [true, true, true]);
    // A closed slot it waits for no one in, and a late join may take.
    state.set_player(&setup, 2, 2);
    assert_eq!(state.players(&setup), 2);
    state.slots[1].team = Some(1);
    let shell = ShellArgs {
        mode: "modes/game".into(),
        data: "my data".into(),
    };
    let map = MapName::parse("arena").unwrap();
    let played = |state: &SetupState| {
        let line = state.command_line(&setup, &map, &shell);
        let line = CommandLine::try_parse_from([OsString::from("client")].into_iter().chain(line));
        let Ok(ClientJob::Session(args)) = ClientJob::try_from(line.unwrap()) else {
            panic!("the line starts a session");
        };
        *args
    };
    // The host plays by the player's key of the data directory, which the lobby knows them by.
    let args = played(&state);
    assert_eq!(
        args.key,
        Some(ClientLayout::at(shell.data.clone()).key_file())
    );
    let PlayedServer::Hosted {
        server,
        waits,
        port,
    } = args.server
    else {
        panic!("the session is hosted");
    };
    assert_eq!(waits, [PlayerSlot::new(1)]);
    assert_eq!(port, 0);
    assert_eq!(server.data, shell.data);
    assert!(server.bots.is_empty());
    let teams: Vec<(u32, &str)> = (server.teams.iter())
        .map(|pick| (pick.player_slot.get(), pick.team.as_str()))
        .collect();
    assert_eq!(teams, [(1, "player_2")]);
    // The skirmish's setup comes back as the player left it, the bot `new` gave slot 1 its own,
    // and the host's map its own too; a skirmish leaves its open slot empty as its closed one.
    state.map = 1;
    state.open_to(&setup, SetupPlay::Skirmish);
    assert_eq!(state.play(), SetupPlay::Skirmish);
    assert_eq!(state.map, 0);
    let players: Vec<usize> = state.slots.iter().map(|slot| slot.player).collect();
    assert_eq!(players, [0, 1, 0]);
    let PlayedServer::Local(server) = played(&state).server else {
        panic!("the session is local");
    };
    let bots: Vec<(u32, BotArg)> = (server.bots.into_iter())
        .map(|bot| (bot.player_slot.get(), bot.bot))
        .collect();
    assert_eq!(
        bots,
        [(1, BotArg::Mode(DeclaredName::new("builder").unwrap()))]
    );
    assert!(server.teams.is_empty());
    state.set_player(&setup, 1, 0);
    let held = [0, 1, 2].map(|slot| state.holds(&setup, slot));
    assert_eq!(held, [true, false, false]);
    // Hosting again opens anew, of the skirmish's map and options as they are now.
    state.open_to(&setup, SetupPlay::Host);
    let teams: Vec<Option<usize>> = state.slots.iter().map(|slot| slot.team).collect();
    assert_eq!(teams, [None, None, None]);
    assert_eq!(state.map, 0);
}
