//! Checkpoints on a server that keeps its data: taken on their thread at the boundaries due, a
//! restore builds the match from the latest one with a record and replays from there, takes a
//! checkpoint begun with no record again, and the published log verifies with its snapshots; a
//! checkpoint past the seed chain's last segment ends the session aborted, and one whose
//! snapshot is not written ends the server.

use std::num::NonZeroU8;
use std::sync::Arc;

use bevy_app::AppExit;
use campfire_common::{ExitStatus, PlayerSlot, Tick};
use campfire_host::internals::TickHashes;
use campfire_host::{
    AbortError, CheckpointFailed, InputMessageRefused, LogFilled, MatchBeginError, Publisher,
    SeedsRanOut, ServerDir, SessionDir, VitalsSampler,
};
use campfire_math::Num;
use campfire_net::internals::SimServerWorldInternals;
use campfire_net::{ServerVitals, SimServerWorld, StopRequest};
use campfire_net_connection::Connected;
use campfire_net_emulator::LinkModel;
use campfire_net_harness::{InProcessMatch, InProcessSetup};
use campfire_net_stepper::AppId;
use campfire_orders::OrdersDirective;
use campfire_protocol::internals::{JournalRecords, TestKey};
use campfire_protocol::{
    Entropy, InputError, Outcome, SeedChain, SegmentCount, SessionLog, Signer,
};
use campfire_runner::SessionWorld;
use campfire_store::internals::TestDir;
use campfire_store::{EntryKind, InputFile};
use campfire_units::GroundPoint;

use crate::{PlayedMatch, published_replay, session_log, snapshots};

/// The chain of the scenario's sessions, of room for three checkpoints.
const SEED_CHAIN: SeedChain = SeedChain::new([9; 32], SegmentCount::new(4).unwrap());

/// The scenario's match, its server's data in `scratch`, checkpointed before ticks 30 and 160,
/// after 180 steps with both records logged; with the state hash after each tick the server ran.
/// The second checkpoint's delta holds the changes from tick 130 on: the server sent those before
/// it, 100 ticks after the first.
fn checkpointed(test_dir: &TestDir) -> PlayedMatch {
    let mut local = InProcessMatch::new(InProcessSetup::duo(LinkModel::perfect(), SEED_CHAIN));
    local.keep_data(test_dir.path("data"));
    local.start_match();
    local.play_by_team(InProcessMatch::SCENARIO_SCRIPTS);
    for tick in [30, 160] {
        local
            .server_mut()
            .world_mut()
            .request_checkpoint(Tick::new(tick));
    }
    // The steps outrun the disk: each waits for its checkpoint's snapshot to be written.
    for steps in [40, 140] {
        for _ in 0..steps {
            local.step();
        }
        local.server_mut().world_mut().settle_checkpoint();
    }
    // The live log holds its latest checkpoint alone, as its journal holds the first.
    assert_eq!(session_log(&local).checkpoints().count(), 1);
    // Each second the server sampled read its journal, which took records, and its checkpoint
    // thread.
    let sampler = (local.server().world()).resource::<VitalsSampler<ServerVitals>>();
    assert!(sampler.ring().latest().is_some());
    for sample in sampler.ring() {
        assert!(sample.checkpoints_held_back.is_some());
        let journal = sample.journal.unwrap();
        assert!(journal.behind.bound > 0);
    }
    let records: u64 = (sampler.ring().iter())
        .map(|sample| sample.journal.unwrap().records)
        .sum();
    assert!(records > 0);
    let hashes = local
        .server()
        .world()
        .resource::<TickHashes>()
        .get()
        .to_vec();
    PlayedMatch {
        game: local,
        hashes,
    }
}

#[test]
fn a_restart_resumes_from_the_latest_checkpoint_and_its_log_verifies_with_its_snapshots() {
    let test_dir = TestDir::new();
    let PlayedMatch {
        game: mut local,
        hashes: before,
    } = checkpointed(&test_dir);
    let cut = local.next_tick(AppId::Server);
    local.restart_server();
    // The restore builds the match from the snapshot before tick 160, and replays from there.
    let world = local.server().world();
    let at = usize::try_from(cut).unwrap();
    assert_eq!(world.resource::<TickHashes>().get(), &before[160..at]);
    assert_eq!(local.next_tick(AppId::Server), cut);
    for _ in 0..30 {
        local.step();
    }
    let snapshots = snapshots(&test_dir, &local);
    assert_eq!(published_replay(&mut local, &snapshots).run(), Ok(()));
}

#[test]
fn an_abort_resumes_from_the_latest_checkpoint_as_a_restart_does() {
    // Stopped after its checkpoint before tick 160: the abort builds the match from that
    // snapshot, and its aborted result holds the state the server left.
    let test_dir = TestDir::new();
    let PlayedMatch {
        game: mut local,
        hashes: before,
    } = checkpointed(&test_dir);
    let cut = local.next_tick(AppId::Server);
    let snapshots = snapshots(&test_dir, &local);
    let latest = session_log(&local).checkpoints().last().unwrap().snapshot;
    local.stop_server();
    let data = ServerDir::open(&test_dir.path("data")).unwrap();
    let abort = |data: &ServerDir| {
        let session = SessionDir::find(data).unwrap().unwrap();
        let session = session.restore().unwrap().unwrap();
        session.abort(Publisher {
            data,
            packages: local.packages(),
            signer: &Arc::new(Signer::new(TestKey::server(), Entropy::Fixed(6))),
        })
    };
    // With the latest snapshot gone, it reads that snapshot, and fails.
    let latest = snapshots.join(latest.to_string());
    let kept = test_dir.read(&latest);
    test_dir.remove(&latest);
    assert!(matches!(
        abort(&data),
        Err(AbortError::Replay(MatchBeginError::ReadSnapshot(_)))
    ));
    test_dir.write(&latest, kept);
    let file = abort(&data).unwrap();
    let published =
        SessionLog::decode(&InputFile::read(&file, SessionLog::MAX_FILE_LEN).unwrap()).unwrap();
    let result = *published.result().unwrap();
    assert_eq!(
        (result.tick, result.outcome, result.state_hash),
        (Tick::new(cut), Outcome::Aborted, *before.last().unwrap())
    );
}

#[test]
fn a_checkpoint_cut_between_its_begin_and_its_record_is_taken_again() {
    let test_dir = TestDir::new();
    let PlayedMatch {
        game: mut local,
        hashes: before,
    } = checkpointed(&test_dir);
    let second = session_log(&local)
        .checkpoint_at(Tick::new(160))
        .unwrap()
        .clone();
    let snapshots = snapshots(&test_dir, &local);
    let id = session_log(&local).session_id();
    local.stop_server();

    // A crash while the second checkpoint's snapshot was on its thread: the journal holds the
    // ticks the server ran after its begin, and no record, and the snapshot is gone. The record
    // came in its own time, by the disk's: its frame alone goes, so the ticks after the begin
    // stay whatever frame it came in.
    let journal = test_dir
        .path("data/sessions")
        .join(id.to_string())
        .join("journal");
    let bytes = test_dir.read(&journal);
    let framed = JournalRecords::read(&bytes).unwrap();
    let done: Vec<_> = framed
        .frames()
        .filter(|framed| framed.record[0] == 4)
        .map(|framed| framed.frame)
        .collect();
    assert_eq!(done.len(), 2);
    let without = [&bytes[..done[1].start], &bytes[done[1].end..]].concat();
    test_dir.write(&journal, without);
    let file = snapshots.join(second.snapshot.to_string());
    test_dir.remove(&file);

    // The restore builds the match from the first checkpoint, replays to the cut, and takes the
    // second again as its replay passes tick 160: the same record, its snapshot written again.
    let stopped = ServerDir::open(&test_dir.path("data")).unwrap();
    let dir = SessionDir::find(&stopped).unwrap().unwrap();
    let cut = dir.restore().unwrap().unwrap().log.next_tick();
    drop(stopped);
    assert!(cut > Tick::new(160), "{cut}");
    local.restart_server();
    let world = local.server().world();
    let at = usize::try_from(cut.get()).unwrap();
    assert_eq!(world.resource::<TickHashes>().get(), &before[30..at]);
    let again = session_log(&local).checkpoint_at(Tick::new(160)).unwrap();
    assert_eq!(
        (again.state_hash, again.snapshot, &again.carry),
        (second.state_hash, second.snapshot, &second.carry)
    );
    assert!(test_dir.exists(&file));
    assert_eq!(published_replay(&mut local, &snapshots).run(), Ok(()));
}

#[test]
fn a_checkpoint_past_the_seed_chain_or_a_full_log_ends_the_session() {
    // A chain of one segment: the checkpoint before tick 30 would start a second.
    let test_dir = TestDir::new();
    let mut local = InProcessMatch::new(InProcessSetup::duo(
        LinkModel::perfect(),
        InProcessMatch::SEED_CHAIN,
    ));
    local.keep_data(test_dir.path("data"));
    local.start_match();
    local
        .server_mut()
        .world_mut()
        .request_checkpoint(Tick::new(30));
    for _ in 0..60 {
        local.step();
    }
    let result = *session_log(&local).result().unwrap();
    assert_eq!(
        (result.tick, result.outcome),
        (Tick::new(30), Outcome::Aborted)
    );
    assert_eq!(local.next_tick(AppId::Server), 30);
    assert_eq!(
        local.log_check().take::<SeedsRanOut>(),
        [SeedsRanOut {
            tick: Tick::new(30)
        }]
    );

    // A log full once tick 9 ran, as weeks of play would leave it, past the frame that passed the
    // boundary before tick 10: the session ends at the next boundary, before tick 11, and its
    // log, within its file's bound, decodes. With the most room a full log has, a byte less than
    // its largest record, it takes the order a player gives then; with none it refuses the
    // order's packet, which is not their client's doing, so their link stays, as their seat does,
    // where a packet their client forged ends both.
    let full = InputMessageRefused {
        player_slot: PlayerSlot::new(0),
        next_tick: Tick::new(10),
        error: InputError::LogFull,
    };
    for (room, refused) in [(u64::MAX, vec![]), (0, vec![full])] {
        let test_dir = TestDir::new();
        let mut local = InProcessMatch::new(InProcessSetup::duo(LinkModel::perfect(), SEED_CHAIN));
        local.keep_data(test_dir.path("data"));
        local.start_match();
        while local.next_tick(AppId::Server) < 10 {
            local.step();
        }
        local.server_mut().world_mut().session_mut().fill_log(room);
        let to = GroundPoint {
            x: Num::int(1),
            z: Num::int(1),
        };
        local.order(0, OrdersDirective::Move { to });
        for _ in 0..30 {
            local.step();
        }
        assert_eq!(
            local.log_check().take::<InputMessageRefused>(),
            refused,
            "{room}"
        );
        let link = local.link(0);
        let server_world = local.server().world();
        assert_eq!(
            server_world.link_player_slot(link),
            Some(PlayerSlot::new(0)),
            "{room}"
        );
        assert!(server_world.entity(link).contains::<Connected>(), "{room}");
        let result = *session_log(&local).result().unwrap();
        assert_eq!(
            (result.tick, result.outcome),
            (Tick::new(11), Outcome::Aborted),
            "{room}"
        );
        assert_eq!(
            local.log_check().take::<LogFilled>(),
            [LogFilled {
                tick: Tick::new(11)
            }],
            "{room}"
        );
        let shape = local
            .server_mut()
            .world_mut()
            .session_mut()
            .close_journal()
            .unwrap();
        let held = session_log(&local);
        let revealed = held.revealed_seeds().unwrap();
        let last = revealed.seed(held.segment()).unwrap().clone();
        let data = local.server().world().resource::<ServerDir>();
        let file = SessionDir::publish(data, held.session_id(), &shape, &last).unwrap();
        SessionLog::decode(&InputFile::read(&file, SessionLog::MAX_FILE_LEN).unwrap()).unwrap();
    }
}

#[test]
fn a_snapshot_not_written_ends_the_server_with_its_exit_code() {
    // A file holds the place of the session's snapshots' directory, so the snapshot of the
    // checkpoint before tick 30 is not written, on every OS.
    let test_dir = TestDir::new();
    let mut local = InProcessMatch::new(InProcessSetup::duo(LinkModel::perfect(), SEED_CHAIN));
    local.keep_data(test_dir.path("data"));
    local.start_match();
    let place = snapshots(&test_dir, &local);
    test_dir.write(&place, b"");
    local
        .server_mut()
        .world_mut()
        .request_checkpoint(Tick::new(30));
    for _ in 0..40 {
        local.step();
    }
    // The fault reaches `Faults`, a snapshot's, which ends the server.
    let world = local.server_mut().world_mut();
    world.settle_checkpoint();
    let code = NonZeroU8::new(ExitStatus::Storage.code()).unwrap();
    assert_eq!(
        world.exit_due(StopRequest::NotAsked),
        Some(AppExit::Error(code))
    );
    assert_eq!(world.exit_due(StopRequest::NotAsked), None);
    assert_eq!(session_log(&local).checkpoint_at(Tick::new(30)), None);
    assert_eq!(local.log_check().take::<CheckpointFailed>().len(), 1);
    assert_eq!(test_dir.kind(&place), Some(EntryKind::File));
}
