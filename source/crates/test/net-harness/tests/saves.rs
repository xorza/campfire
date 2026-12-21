//! A player's saves and loads on a local server: a save makes a checkpoint at the boundary after
//! the next tick, unless the mode alone saves; a quick load goes back to the latest save in place,
//! at the speed the match plays at, each client's link up throughout, every client plays on from
//! it, and the published log's segments verify. A save due as the server stopped begins as its
//! restore reaches the boundary.

use std::num::NonZeroU32;
use std::time::Duration;

use bevy_ecs::entity::Entity;
use bevy_time::{Time, Virtual};
use campfire_common::{AfterLeave, PlayerSlot, Tick};
use campfire_host::{
    InputsDiscarded, JoinState, JournalCommand, JournalRefusal, JournalRefused, JournalWatch,
    PaceSpeed, ServerDir, SessionDir, SessionTimes,
};
use campfire_math::Vec3;
use campfire_mode::{PlayersData, SaveBy, SavesData};
use campfire_net_connection::Connected;
use campfire_net_emulator::LinkModel;
use campfire_net_harness::{InProcessMatch, InProcessSetup};
use campfire_net_stepper::AppId;
use campfire_net_timeline::TimelineRate;
use campfire_protocol::internals::JournalRecords;
use campfire_protocol::{SeedChain, SegmentCount, SessionLog};
use campfire_runner::{Replay, SessionWorld};
use campfire_session::internals::SimServerWorldInternals;
use campfire_session::{LinkLossCause, LinkLost, PendingJournalCommands};
use campfire_sim::{MatchRate, SimWorld};
use campfire_store::InputFile;
use campfire_store::internals::TestDir;
use campfire_units::Destination;

use crate::{destination, session_log};

/// A chain of room for three checkpoints.
const SEED_CHAIN: SeedChain = SeedChain::new([9; 32], SegmentCount::new(4).unwrap());

/// The scenario's match, its mode's `[saves] by` `save_by`, its server keeping its data in
/// `scratch`, after 30 steps.
fn playing(test_dir: &TestDir, save_by: SaveBy) -> InProcessMatch {
    let saves = SavesData {
        by: save_by,
        autosave_ms: None,
    };
    let mut local = started(test_dir, saves);
    for _ in 0..30 {
        local.step();
    }
    local
}

/// The scenario's match, its mode's `[saves]` `saves`, its server keeping its data in `scratch`, as
/// it starts.
fn started(test_dir: &TestDir, saves: SavesData) -> InProcessMatch {
    let setup = InProcessSetup::duo(LinkModel::perfect(), SEED_CHAIN)
        .into_builder()
        .saves(saves)
        .build();
    let mut local = InProcessMatch::new(setup);
    local.keep_data(test_dir.path("data"));
    local.start_match();
    local.play_by_team(InProcessMatch::SCENARIO_SCRIPTS);
    local
}

fn command(local: &mut InProcessMatch, command: JournalCommand) {
    let world = local.client_mut(0).world_mut();
    world.resource_mut::<PendingJournalCommands>().push(command);
}

/// How many loads the journal of `local`'s session, kept in `scratch`, records, once its writer
/// thread, which writes in its own time, synced every record the log took.
fn loads(test_dir: &TestDir, local: &InProcessMatch) -> usize {
    let watch = local.server().world().resource::<JournalWatch>().0.clone();
    assert!(
        watch.wait_settled(Duration::from_secs(5)),
        "the journal's writer syncs"
    );
    let id = session_log(local).session_id().to_string();
    let journal = test_dir
        .path("data")
        .join("sessions")
        .join(id)
        .join("journal");
    let bytes = test_dir.read(&journal);
    // A load's record is the journal's kind 7.
    let journal = JournalRecords::read(&bytes).unwrap();
    journal.records().filter(|record| record[0] == 7).count()
}

/// Whether the server's link to each client is still the one of `links`, and connected.
fn linked(local: &InProcessMatch, links: [Entity; 2]) -> bool {
    (0..2).all(|client| {
        let link = links[client];
        local.link(client) == link && local.server().world().get::<Connected>(link).is_some()
    })
}

fn playing_on(local: &InProcessMatch) -> bool {
    (0..2).all(|client| {
        let state = local.client(client).world().resource::<JoinState>();
        state.playing_clock().is_some()
    })
}

#[test]
fn a_players_save_is_refused_when_the_mode_alone_saves() {
    let test_dir = TestDir::new();
    let mut local = playing(&test_dir, SaveBy::Mode);
    command(&mut local, JournalCommand::Save);
    for _ in 0..10 {
        local.step();
    }
    assert_eq!(session_log(&local).segment(), 0);
    assert_eq!(
        local.log_check().take::<JournalRefused>(),
        [JournalRefused {
            refusal: JournalRefusal::ByMode,
        }]
    );
}

#[test]
fn a_load_plays_a_leavers_takeover_script_on_from_its_leave() {
    // Client 1 leaves after a second of grace, and its slot becomes a bot's, which plays the
    // takeover script from the tick its leave applies in: a walk to (−3, 2) 2 ticks after, and
    // one to (5, 5) 90 ticks after. A save after the first walk, and a load of it 20 ticks on:
    // the driver planned again holds the script still, and plays it on from the leave the log
    // holds, so the second walk comes at its tick, after the save's.
    let test_dir = TestDir::new();
    let saves = SavesData {
        by: SaveBy::Player,
        autosave_ms: None,
    };
    let setup = InProcessSetup::duo(LinkModel::perfect(), SEED_CHAIN)
        .into_builder()
        .saves(saves)
        .rules(PlayersData {
            late_join: false,
            bot_takeover: false,
            leaver: AfterLeave::Bot,
            ..PlayersData::DEFAULT
        })
        .times(SessionTimes::new(1, 1))
        .takeover(Some(
            "[[order]]\ntick = 2\ndirective.orders.move.to = [-3, 2]\n[[order]]\ntick = 90\n\
             directive.orders.move.to = [5, 5]\n",
        ))
        .build();
    let mut local = InProcessMatch::new(setup);
    local.keep_data(test_dir.path("data"));
    local.start_match();
    let world = local.server().world();
    let player_slot = world.link_player_slot(local.link(1)).unwrap();
    local.cut_link(1);
    for _ in 0..40 {
        if !session_log(&local).changes().is_empty() {
            break;
        }
        local.step();
    }
    let [left] = <[_; 1]>::try_from(session_log(&local).changes()).unwrap();
    let left = left.tick.get();
    let walks = |x: i32, z: i32| Destination::to(Some(Vec3::from((x, 0, z))));
    let step_to = |local: &mut InProcessMatch, tick: u64| {
        while session_log(local).next_tick().get() < tick {
            local.step();
        }
    };
    step_to(&mut local, left + 6);
    assert_eq!(destination(&local, player_slot), walks(-3, 2));

    command(&mut local, JournalCommand::Save);
    for _ in 0..10 {
        local.step();
    }
    local.server_mut().world_mut().settle_checkpoint();
    let save = session_log(&local).checkpoints().next().unwrap().tick;
    assert!(save.get() < left + 90, "{save:?} {left}");
    for _ in 0..20 {
        local.step();
    }
    command(&mut local, JournalCommand::LoadLatest);
    for _ in 0..10 {
        local.step();
        if session_log(&local).next_tick() == save {
            break;
        }
    }
    assert_eq!(session_log(&local).next_tick(), save);
    // It stands where its first walk ended until the script's second order.
    step_to(&mut local, left + 90);
    assert_eq!(destination(&local, player_slot), Destination::default());
    step_to(&mut local, left + 94);
    assert_eq!(destination(&local, player_slot), walks(5, 5));
    // The client whose link was cut found it lost, once its retries ended.
    let lost = LinkLost {
        cause: LinkLossCause::RetriesEnded,
    };
    assert_eq!(local.log_check().take::<LinkLost>(), [lost]);
}

#[test]
fn a_quick_load_goes_back_to_the_save_and_every_client_plays_on_from_it() {
    let test_dir = TestDir::new();
    let mut local = playing(&test_dir, SaveBy::Player);

    // The save: a checkpoint at the boundary after the tick that runs next, segment 1.
    command(&mut local, JournalCommand::Save);
    for _ in 0..10 {
        local.step();
    }
    local.server_mut().world_mut().settle_checkpoint();
    let save = session_log(&local).checkpoints().next().unwrap().clone();
    assert_eq!(save.segment, 1);
    for _ in 0..30 {
        local.step();
    }
    assert!(session_log(&local).next_tick() > save.tick);

    // The quick load, at speed 2, pressed twice in one frame: the server loads once, in place,
    // at that speed, the match at the save's tick and in its state, the log holding nothing after
    // it, and each client's link up throughout.
    local.pace().set_speed(PaceSpeed::Double);
    let links = [0, 1].map(|client| local.link(client));
    command(&mut local, JournalCommand::LoadLatest);
    command(&mut local, JournalCommand::LoadLatest);
    for _ in 0..10 {
        local.step();
        assert!(linked(&local, links));
        if session_log(&local).next_tick() == save.tick {
            break;
        }
    }
    let world = local.server().world();
    assert_eq!(session_log(&local).next_tick(), save.tick);
    assert_eq!(world.state_hash(), save.state_hash);
    // At speed 2 the timelines run at twice the session's 30 Hz, 60 Hz, whose tick is
    // 16,666,666.6… ns, to the nearest 16,666,667, and a frame runs 9 ticks at most
    // (08-sessions.md, A burst after a stall runs 9 ticks at most).
    let session = MatchRate::new(local.packages().manifest().tick_hz.default()).rate();
    let doubled = PaceSpeed::Double.rate(session);
    assert_eq!(doubled.hz(), Some(NonZeroU32::new(60).unwrap()));
    assert_eq!(world.resource::<TimelineRate>().0, doubled);
    assert_eq!(
        world.resource::<Time<Virtual>>().max_delta(),
        Duration::from_nanos(16_666_667 * 9)
    );
    assert_eq!(
        session_log(&local).checkpoints().collect::<Vec<_>>(),
        [&save]
    );
    assert_eq!(loads(&test_dir, &local), 1);

    // Every client joins again on its link and plays on from the save.
    for _ in 0..300 {
        local.step();
        assert!(linked(&local, links));
        if playing_on(&local) && local.next_tick(AppId::Server) > save.tick.get() + 30 {
            break;
        }
    }
    assert!(playing_on(&local));
    assert!(local.next_tick(AppId::Server) > save.tick.get() + 30);
    // Each client runs at its server's rate, which the server told it (08-sessions.md, A server
    // plays at the rate it sustains, and its clients at its rate).
    for client in [0, 1] {
        let world = local.app(AppId::Client(client)).world();
        assert_eq!(world.resource::<TimelineRate>().0, doubled, "{client}");
        assert_eq!(
            world.resource::<Time<Virtual>>().max_delta(),
            Duration::from_nanos(16_666_667 * 9)
        );
    }
    // Each player's order after the save never applies.
    let mut discarded = local.log_check().take::<InputsDiscarded>();
    discarded.sort_by_key(|event| event.player_slot);
    let player_slots = [0, 1].map(PlayerSlot::new);
    assert_eq!(
        discarded,
        player_slots.map(|player_slot| InputsDiscarded {
            player_slot,
            count: 1
        })
    );

    // The published log holds the segment before the save and the one after it, and verifies.
    local.server_mut().world_mut().end_session().unwrap();
    let shape = local
        .server_mut()
        .world_mut()
        .session_mut()
        .close_journal()
        .unwrap();
    let held = session_log(&local);
    let revealed = held.revealed_seeds().unwrap();
    let last = revealed.seed(held.segment()).unwrap().clone();
    let id = held.session_id();
    let data = local.server().world().resource::<ServerDir>();
    let file = SessionDir::publish(data, id, &shape, &last).unwrap();
    let bytes = InputFile::read(&file, SessionLog::MAX_FILE_LEN).unwrap();
    let published = SessionLog::decode(&bytes).unwrap();
    assert_eq!(published.checkpoints().collect::<Vec<_>>(), [&save]);
    let mut replay = Replay::of(published, local.packages()).unwrap();
    assert_eq!(replay.run(), Ok(()));
}

#[test]
fn a_save_due_as_the_server_stopped_begins_as_its_restore_reaches_the_boundary() {
    // An autosave every second, every 30 ticks of the lane mode.
    let test_dir = TestDir::new();
    let saves = SavesData {
        by: SaveBy::Player,
        autosave_ms: NonZeroU32::new(1000),
    };
    let mut local = started(&test_dir, saves);
    for _ in 0..40 {
        local.step();
    }
    local.server_mut().world_mut().settle_checkpoint();
    let save = session_log(&local).checkpoints().next().unwrap().clone();
    assert_eq!((save.segment, save.tick), (1, Tick::new(30)));
    let id = session_log(&local).session_id();
    local.stop_server();

    // A stop after tick 29, before the save began: the journal ends before its begin, and its
    // snapshot is gone.
    let session = test_dir.path("data").join("sessions").join(id.to_string());
    let journal = session.join("journal");
    let bytes = test_dir.read(&journal);
    let framed = JournalRecords::read(&bytes).unwrap();
    let mut begins = framed.frames().filter(|framed| framed.record[0] == 6);
    let begun = begins
        .next()
        .expect("the journal holds the save's begin")
        .frame
        .start;
    test_dir.write(&journal, &bytes[..begun]);
    let snapshot = session.join("snapshots").join(save.snapshot.to_string());
    test_dir.remove(&snapshot);

    // The restore replays to tick 30 and begins the save there: the same record, its snapshot
    // written again.
    local.restart_server();
    assert_eq!(local.next_tick(AppId::Server), 30);
    local.server_mut().world_mut().settle_checkpoint();
    assert_eq!(session_log(&local).checkpoint_at(save.tick), Some(&save));
    assert!(test_dir.exists(&snapshot));
}
