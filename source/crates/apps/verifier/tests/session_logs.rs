//! The first half of the prototype's gate, without the network: a match of the test lane mode run
//! from its session log and the replay of that log in a bare `World` agree on the state hash after
//! every tick, and so does the replay of the log's file with the packages a verifier holds. So does
//! the MOBA 3v3's, whose players learn ranks.

use std::num::NonZeroU32;
use std::ops::Range;
use std::path::Path;

use campfire_actions::{ActionProgress, ActionSlots, AttackAim};
use campfire_capabilities::{Match, Order, Release};
use campfire_common::ErrorReport;
use campfire_common::{
    AfterLeave, PackageFingerprint, PlayerSlot, StateHash, Tick, Ticks, Version,
};
use campfire_harness::{FixedMatch, FixedSession, HashTrail, HeroWalk, MatchUnits, Moba3v3};
use campfire_log::internals::LogCheck;
use campfire_math::{Num, Vec3};
use campfire_orders::OrdersDirective;
use campfire_package::{ModePackages, StoreError};
use campfire_package_disk::{PackageDir, PackageStore};
use campfire_projectiles::Projectile;
use campfire_protocol::internals::{JournalRecords, TestKey};
use campfire_protocol::{
    InputRules, JournalFrames, JournalShape, LeaveReason, Outcome, PlayerSlotChange,
    PlayerSlotChangeKind, PlayerSlotPlan, RecordSink, SeedError, ServerInput, ServerSeed,
    ServerSeeds, SessionLog, SessionResult, SessionTerms, SnapshotFingerprint, Taken,
};
use campfire_runner::{
    PlayerSlotRuleError, Replay, ReplayError, ResultMismatch, ResumeAt, ResumeError,
    ServerInputRefusal, Session, SessionSource, SessionWorld, SnapshotCheckError, StartError,
    TermsError, UncheckedSource,
};
use campfire_sim::{EntityIndex, SimRng, SimWorld, StableId, StateRegistry};
use campfire_store::internals::{PinnedFile, TestDir};
use campfire_store::{AppendWriter, PathError, ReadError};
use campfire_test_packages::{Edit, PackageTree, TestMode};
use campfire_threads::ThreadName;
use campfire_units::{Destination, GroundPoint, Life};
use campfire_values::Rank;
use campfire_verifier::{VerifyError, show_log, verify_file, verify_log};

/// Long enough for every order to apply, and for the hero to arrive.
const TICKS: u64 = 40;

/// A move order as the player sends it.
#[derive(Debug)]
struct Sent {
    /// The tick it arrives before.
    arrives: u64,
    stamp: u64,
    x: i64,
    z: i64,
    applied: Tick,
}

/// At a quarter meter a tick, straight lines take exactly 4 ticks a meter.
const ORDERS: [Sent; 2] = [
    // Toward (0, 5), from the spawn at (0, −2): 5.5 m in ticks 0 to 21.
    Sent {
        arrives: 0,
        stamp: 0,
        x: 0,
        z: 5,
        applied: Tick::new(0),
    },
    // Stamped 2 ticks ahead; from (0, 3.5), 2.5 m to (−2, 5): ticks 22 to 31.
    Sent {
        arrives: 20,
        stamp: 22,
        x: -2,
        z: 5,
        applied: Tick::new(22),
    },
];

fn packages() -> ModePackages {
    TestMode::Lane.packages()
}

fn store() -> PackageStore {
    PackageStore::scan(&PackageDir::workspace("")).unwrap()
}

/// The packages `log`'s terms name, from the store, as the verifier's binary finds them.
fn from_store(log: &SessionLog) -> ModePackages {
    let terms = &log.header().terms;
    ModePackages::found(&store(), terms.mode, &terms.map, &terms.dependencies).unwrap()
}

/// What refuses the replay of `log` on the packages its terms name in `store`, as the verifier's
/// binary starts one; none when it starts.
fn refusal(log: &SessionLog, store: &PackageStore) -> Option<VerifyError> {
    verify_log(&encoded(log), store, None).err()
}

/// A session of the test lane mode at its 30 ticks a second, for its one player, whose inputs
/// may come 3 ticks early, and whose payloads hold the least the engine's inputs need.
fn session() -> FixedSession {
    let rules = InputRules {
        max_lead: Ticks::new(3),
        max_payload_len: Release::LEAST_PAYLOAD_LEN,
        max_per_tick: 4,
    };
    FixedSession::new(packages(), 1).rules(rules)
}
/// Where player `player_slot`'s hero stands and walks to.
fn hero(game: &Match, player_slot: u32) -> HeroWalk {
    let units = MatchUnits::of(game);
    HeroWalk::of(units.unit(units.hero(player_slot)))
}

#[derive(Debug)]
pub(super) struct Run {
    pub(super) fixed: FixedMatch,
    /// The state after each tick.
    trail: HashTrail,
}

/// Runs a match in which the player sends `orders`.
fn run(orders: &[&Sent], ticks: u64) -> Run {
    let mut fixed = session().start();
    let mut trail = HashTrail::default();
    play(&mut fixed, orders, 0..ticks, &mut trail);
    fixed.game_mut().session_mut().reveal_seed();
    Run { fixed, trail }
}

/// Runs `ticks` of `fixed`, the player sending `orders` as they arrive, and records each tick's
/// state into `trail`.
fn play(fixed: &mut FixedMatch, orders: &[&Sent], ticks: Range<u64>, trail: &mut HashTrail) {
    for tick in ticks {
        for sent in orders.iter().filter(|sent| sent.arrives == tick) {
            let payload = move_order(fixed, 0, sent.x, sent.z);
            assert_eq!(
                fixed.send(0, Tick::new(sent.stamp), &payload),
                sent.applied,
                "{sent:?}"
            );
        }
        fixed.game_mut().run_tick_alone();
        trail.record(fixed.game());
    }
}

/// The orders' match to tick 72, checkpointed with a full snapshot, written into `snapshot`,
/// before tick 40, its record's state hash `hash` when given, and ended with `outcome`, as the
/// mode ended it when none is given; the match, and its state after each tick.
pub(super) fn checkpointed(
    snapshot: &mut Vec<u8>,
    hash: Option<StateHash>,
    outcome: Option<Outcome>,
) -> Run {
    let mut fixed = session().start();
    let mut trail = HashTrail::default();
    let orders = ORDERS.each_ref();
    play(&mut fixed, &orders, 0..40, &mut trail);
    fixed.game_mut().session_mut().begin_checkpoint().unwrap();
    let mut record = fixed.game().checkpoint(snapshot).unwrap();
    record.state_hash = hash.unwrap_or(record.state_hash);
    fixed
        .game_mut()
        .session_mut()
        .serve_checkpoint(record)
        .unwrap();
    play(&mut fixed, &orders, 40..72, &mut trail);
    let game = fixed.game_mut();
    let ended = game.session_result();
    let result = SessionResult {
        outcome: outcome.unwrap_or(ended.outcome),
        ..ended
    };
    game.session_mut().serve_result(result).unwrap();
    game.session_mut().reveal_seed();
    Run { fixed, trail }
}

/// The replay of `fixed`'s log file on `named`, the packages it names, its state after each tick,
/// and how it ended.
fn replayed<'p>(
    fixed: &FixedMatch,
    named: &'p ModePackages,
) -> (Replay<'p>, HashTrail, Result<(), ReplayError>) {
    let decoded = SessionLog::decode(&encoded(fixed.game().session().log())).unwrap();
    let mut replay = Replay::of(decoded, named).unwrap();
    let mut trail = HashTrail::default();
    let end = loop {
        match replay.run_tick() {
            Ok(true) => trail.record(replay.game()),
            Ok(false) => break Ok(()),
            Err(error) => break Err(error),
        }
    };
    (replay, trail, end)
}

/// A journal on disk, as a server keeps one: the store's append writer, which the log frames its
/// records into.
#[derive(Debug)]
struct FileJournal(AppendWriter);

impl RecordSink for FileJournal {
    fn append(&self, records: u64, write: &mut dyn FnMut(&mut Vec<u8>)) {
        self.0.append(records, write);
    }
}

#[test]
fn a_matchs_journal_publishes_the_log_its_twin_of_no_journal_holds() {
    // The orders' match, journaled from its start, checkpointed before tick 40 and ended before
    // tick 72, and its twin, which keeps no journal; the journal on disk holds every record once
    // the match drops.
    let test_dir = TestDir::new();
    let path = test_dir.path("journal");
    let mut fixed = session().start();
    let mut twin = session().start();
    fixed
        .game_mut()
        .session_mut()
        .keep_journal(Box::new(FileJournal(
            AppendWriter::create(ThreadName::fixture("journal"), &path, JournalFrames::TAG)
                .unwrap(),
        )));
    let orders = ORDERS.each_ref();
    for game in [&mut fixed, &mut twin] {
        let mut trail = HashTrail::default();
        play(game, &orders, 0..40, &mut trail);
        game.checkpoint(&mut Vec::new());
        play(game, &orders, 40..72, &mut trail);
        game.end();
    }
    // The journaled log forgot what came before its checkpoint; its twin holds every entry.
    let held = fixed.game().session().log();
    assert_eq!(held.next_tick(), twin.game().session().log().next_tick());
    drop(fixed);
    let file = test_dir.read(&path);
    let mut published = Vec::new();
    let mut walk = |visit: &mut dyn FnMut(&[u8])| {
        for record in JournalRecords::read(&file).unwrap().records() {
            visit(record);
        }
        Ok(())
    };
    let shape = JournalShape::read(&mut walk).unwrap();
    SessionLog::publish(&shape, &mut walk, &session().seed(1), &mut published).unwrap();
    assert_eq!(published, encoded(twin.game().session().log()));
    // The log its journal rebuilds forgets the same past, and stands where its twin does.
    let records = JournalRecords::read(&file).unwrap();
    let rebuilt = SessionLog::from_journal(records.records(), Version::ENGINE).unwrap();
    let whole = twin.game().session().log();
    assert_eq!(rebuilt.next_tick(), whole.next_tick());
    assert_eq!(rebuilt.result(), whole.result());
    assert!(rebuilt.checkpoints().eq(whole.checkpoints()));
}

#[test]
fn a_log_checkpointed_at_tick_40_verifies_and_fails_at_the_checkpoint_with_another_hash() {
    // Two segments: the replay reaches the state the checkpoint records, the snapshot restores
    // to it, and the match runs on to the same hashes. The lane match has not ended by tick 72,
    // so the session aborts.
    let mut snapshot = Vec::new();
    let Run { fixed, trail: live } = checkpointed(&mut snapshot, None, None);
    let log = fixed.game().session().log();
    let record = log.checkpoint_at(Tick::new(40)).unwrap().clone();
    assert_eq!(log.segment(), 1);
    assert_eq!(record.snapshot, SnapshotFingerprint::of(&snapshot));
    let ended = SessionResult {
        tick: Tick::new(72),
        outcome: Outcome::Aborted,
        state_hash: fixed.game().state_hash(),
    };
    assert_eq!(log.result(), Some(&ended));
    let named = from_store(fixed.game().session().log());
    let (mut replay, trail, end) = replayed(&fixed, &named);
    assert_eq!(end, Ok(()));
    live.assert_same(&trail);
    // Seeds that reach segment 0 alone do not start the log of two.
    let first = ServerSeeds::new(0, session().seed(0));
    assert!(matches!(
        Session::start_match(
            SessionSource::check(UncheckedSource {
                log: SessionLog::decode(&encoded(log)).unwrap(),
                seeds: first,
                packages: &packages(),
                signer: None,
            })
            .unwrap()
        ),
        Err(StartError::Seed(SeedError::NotRevealed))
    ));
    assert_eq!(replay.check_snapshot(&record, &snapshot), Ok(()));
    // Checked again, the snapshot restores into the target the first check left.
    assert_eq!(replay.check_snapshot(&record, &snapshot), Ok(()));
    let mut other = snapshot.clone();
    *other.last_mut().unwrap() ^= 1;
    assert_eq!(
        replay.check_snapshot(&record, &other),
        Err(SnapshotCheckError::Fingerprint)
    );
    assert_eq!(replay.check_snapshot(&record, &snapshot), Ok(()));
    // The file from the checkpoint on starts no match from tick 0, and replays from the
    // snapshot to the same hashes from tick 40 on.
    let mut cut = Vec::new();
    log.encode_from(1, &mut cut);
    let based = || SessionLog::decode(&cut).unwrap();
    assert!(matches!(
        Replay::of(based(), &named),
        Err(StartError::AtCheckpoint { segment: 1 })
    ));
    let at = ResumeAt {
        segment: 1,
        snapshot: &snapshot,
    };
    let mut from = Replay::from_checkpoint(based(), at, &named).unwrap();
    let resumed = HashTrail::of_replay(&mut from).unwrap();
    assert_eq!(resumed.totals(), &live.totals()[40..]);

    // The record's state hash changed: the replay stops at the checkpoint, and the snapshot
    // restores to another state than it records.
    let forged = StateHash::new([7; 32]);
    let Run { fixed, .. } = checkpointed(&mut snapshot, Some(forged), None);
    let named = from_store(fixed.game().session().log());
    let (mut replay, _, end) = replayed(&fixed, &named);
    let refused = ReplayError::Checkpoint {
        segment: 1,
        tick: Tick::new(40),
        logged: forged,
        replayed: record.state_hash,
    };
    assert_eq!(end, Err(refused));
    let restored = SnapshotCheckError::Hash {
        logged: forged,
        restored: record.state_hash,
    };
    let record = fixed
        .game()
        .session()
        .log()
        .checkpoint_at(Tick::new(40))
        .unwrap()
        .clone();
    assert_eq!(replay.check_snapshot(&record, &snapshot), Err(restored));

    // A result that names a winner of a match that has none.
    let won = Outcome::Won { team: 0 };
    let Run { fixed, .. } = checkpointed(&mut snapshot, None, Some(won));
    let mismatch = ResultMismatch::Outcome {
        logged: won,
        ended: Outcome::Aborted,
    };
    let named = from_store(fixed.game().session().log());
    assert_eq!(
        replayed(&fixed, &named).2,
        Err(ReplayError::Result(mismatch))
    );
}

#[test]
fn run_and_replay_agree_on_every_tick() {
    let Run { fixed, trail: live } = run(&ORDERS.each_ref(), TICKS);
    let game = fixed.game();
    let arrived = HeroWalk {
        position: Vec3::from((-2, 0, 5)),
        destination: Destination::default(),
    };
    assert_eq!(hero(game, 0), arrived);

    let decoded = SessionLog::decode(&encoded(game.session().log())).unwrap();
    let named = from_store(&decoded);
    let mut replay = Replay::of(decoded, &named).unwrap();
    let mut replayed = HashTrail::default();
    while replay.run_tick().unwrap() {
        replayed.record(replay.game());
    }
    live.assert_same(&replayed);
    assert_eq!(hero(replay.game(), 0), arrived);

    // Without the second order the hashes agree until it would apply, at tick 22, and differ
    // from then on: the hash sees the hero move.
    let without = run(&[&ORDERS[0]], TICKS).trail;
    let (live, without) = (live.totals(), without.totals());
    let first_difference = live.iter().zip(without).position(|(a, b)| a != b);
    assert_eq!(first_difference, Some(22));
    assert!(live[22..].iter().zip(&without[22..]).all(|(a, b)| a != b));
}

/// The order that moves player `player_slot`'s hero to (`x`, `z`).
fn move_order(fixed: &FixedMatch, player_slot: u32, x: i64, z: i64) -> Vec<u8> {
    Order::payload(&[Order::one(
        MatchUnits::of(fixed.game()).hero(player_slot),
        OrdersDirective::Move {
            to: GroundPoint {
                x: Num::int(x),
                z: Num::int(z),
            },
        },
    )])
}

/// The hero standing at (`x`, `z`), with nowhere to walk.
fn standing(x: i16, z: i16) -> HeroWalk {
    HeroWalk {
        position: Vec3::from((x, 0, z)),
        destination: Destination::default(),
    }
}

/// Player 0's leave of slot 0, the slot becoming `becomes`.
const fn leave(becomes: AfterLeave) -> ServerInput<'static> {
    ServerInput::Leave {
        player_slot: PlayerSlot::new(0),
        reason: LeaveReason::Asked,
        becomes,
    }
}

/// Sends tick `tick`'s inputs of a lane match whose slot 1 the server's bot plays; the lane
/// mode's `[players]` is the default: no late join, no bot takeover, a leaver's slot reserved.
fn bot_and_returning_player(fixed: &mut FixedMatch, tick: u64) {
    match tick {
        // At a quarter meter a tick, the player's hero walks along z from (0, −2) toward
        // (0, 5), and the bot's 3 m along x from (0, 2) to (3, 2) in ticks 0 to 11.
        0 => {
            let payload = move_order(fixed, 0, 0, 5);
            let _ = fixed.send(0, Tick::new(0), &payload);
            let payload = move_order(fixed, 1, 3, 2);
            let order = ServerInput::Bot {
                player_slot: PlayerSlot::new(1),
                payload: &payload,
            };
            fixed.serve(order).unwrap();
        }
        // The mode refuses a leaver's slot to a bot, and a player in the bot's slot; neither is
        // logged. The player leaves, their slot reserved; their hero walks on, as no rule of the
        // mode acts on a leave.
        10 => {
            assert!(matches!(
                fixed.serve(leave(AfterLeave::Bot)),
                Err(ServerInputRefusal::Rule(PlayerSlotRuleError::Leaver {
                    becomes: AfterLeave::Bot
                }))
            ));
            assert!(matches!(
                fixed.join(1),
                Err(ServerInputRefusal::Rule(PlayerSlotRuleError::BotTakeover))
            ));
            assert_eq!(fixed.game().session().log().next_place().index, 0);
            fixed.serve(leave(AfterLeave::Reserve)).unwrap();
        }
        // They come back, and turn their hero, at (0, 3.5) after 22 ticks, to (−2, 5): 2.5 m in
        // ticks 22 to 31.
        20 => {
            fixed.join(0).unwrap();
            let payload = move_order(fixed, 0, -2, 5);
            let _ = fixed.send(0, Tick::new(22), &payload);
        }
        _ => {}
    }
}

#[test]
fn a_log_with_a_bot_and_a_player_who_leaves_and_returns_replays_to_the_same_hashes() {
    let session = FixedSession::planned(packages(), [PlayerSlotPlan::Player, PlayerSlotPlan::Bot]);
    let mut fixed = session.start();
    let mut live = HashTrail::default();
    for tick in 0..TICKS {
        bot_and_returning_player(&mut fixed, tick);
        fixed.game_mut().run_tick_alone();
        live.record(fixed.game());
    }
    fixed.game_mut().session_mut().reveal_seed();
    let game = fixed.game();
    assert_eq!(
        [hero(game, 0), hero(game, 1)],
        [standing(-2, 5), standing(3, 2)]
    );
    let player_slot = PlayerSlot::new(0);
    let changes = [
        PlayerSlotChange {
            tick: Tick::new(10),
            player_slot,
            kind: PlayerSlotChangeKind::Left {
                becomes: AfterLeave::Reserve,
            },
        },
        PlayerSlotChange {
            tick: Tick::new(20),
            player_slot,
            kind: PlayerSlotChangeKind::Joined { from: Taken::Own },
        },
    ];
    assert_eq!(game.session().log().changes(), changes);

    // Shown as text, the log names its player slots, each tick's entries, the leave at tick 10
    // and the return at tick 20, its seed reveal and that it holds no result.
    let mut text = Vec::new();
    show_log(game.session().log(), &mut text).unwrap();
    let text = String::from_utf8(text).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    let log = game.session().log();
    assert_eq!(lines[0], format!("session {}", log.session_id()));
    let join = lines[2].replace(
        "player slot 0: player of",
        "  server: join of player slot 0 by",
    );
    assert_eq!(
        lines[3..],
        [
            "player slot 1: bot",
            "segment 0 from tick 0",
            "tick 0",
            "  packet: player slot 0 at tick 0, 15 bytes",
            "  server: bot of player slot 1, 18 bytes",
            "tick 10",
            "  server: leave of player slot 0, asked, which becomes Reserve",
            "tick 20",
            join.as_str(),
            "  packet: player slot 0 at tick 22, 18 bytes",
            "seeds revealed through segment 0",
            "no result",
        ]
    );

    // The file decodes to a log that encodes to the same bytes, and replays to the same hashes.
    let bytes = encoded(game.session().log());
    let decoded = SessionLog::decode(&bytes).unwrap();
    assert_eq!(encoded(&decoded), bytes);
    let named = from_store(&decoded);
    let mut replay = Replay::of(decoded, &named).unwrap();
    let mut replayed = HashTrail::default();
    while replay.run_tick().unwrap() {
        replayed.record(replay.game());
    }
    live.assert_same(&replayed);
    assert_eq!(replay.game().session().log().changes(), changes);

    // A log whose server sent the leaver's slot to a bot breaks the mode's rules: the verifier
    // does not start it.
    let mut log = session.log();
    let to_bot = leave(AfterLeave::Bot);
    log.serve(to_bot, &TestKey::server_signer(), None).unwrap();
    log.reveal_seed(session.seed(0));
    let refused = refusal(&log, &store());
    assert!(
        matches!(
            refused,
            Some(VerifyError::Start(StartError::PlayerSlotRule {
                change: PlayerSlotChange { tick, .. },
                error: PlayerSlotRuleError::Leaver { becomes: AfterLeave::Bot },
            })) if tick == Tick::new(0)
        ),
        "{refused:?}"
    );
}

#[test]
fn a_3v3_log_with_learn_orders_verifies_with_its_checkpoint() {
    // The showcase's 3v3, whose heroes spawn in tick 19 and learn in ticks 21 to 26, through
    // tick 60, checkpointed before tick 40, and again to tick 40 without the checkpoint, with
    // the draws each opens in ticks 39 and 40.
    let moba = Moba3v3::showcase();
    let mut snapshot = Vec::new();
    let play = |checkpoint: bool, last: u64, snapshot: &mut Vec<u8>| {
        let mut fixed = moba.start();
        let mut trail = HashTrail::default();
        let mut draws = Vec::new();
        for tick in 0..=last {
            if checkpoint && tick == 40 {
                fixed.checkpoint(snapshot);
            }
            moba.play_tick(&mut fixed);
            trail.record(fixed.game());
            if (39..=40).contains(&tick) {
                draws.push(fixed.game().resource::<SimRng>().opener());
            }
        }
        fixed.end();
        (fixed, trail, draws)
    };
    let (fixed, live, draws) = play(true, 60, &mut snapshot);
    let decoded = SessionLog::decode(&encoded(fixed.game().session().log())).unwrap();
    let mut replay = Replay::of(decoded, moba.packages()).unwrap();
    let record = replay
        .game()
        .session()
        .log()
        .checkpoint_at(Tick::new(40))
        .unwrap()
        .clone();
    assert_eq!(replay.check_snapshot(&record, &snapshot), Ok(()));
    let mut replayed = HashTrail::default();
    while replay.run_tick().unwrap() {
        replayed.record(replay.game());
    }
    live.assert_same(&replayed);
    // From tick 40 the match draws from segment 1's seed: the same match without the
    // checkpoint, which draws from segment 0's to the end, plays the same ticks and draws the
    // same through tick 39, and draws otherwise in tick 40.
    let (_, unbroken, unbroken_draws) = play(false, 40, &mut Vec::new());
    assert_eq!(live.totals()[..=40], *unbroken.totals());
    assert_eq!(draws[0], unbroken_draws[0]);
    assert_ne!(draws[1], unbroken_draws[1]);
    // The replay learned what the match did: each hero its ultimate, its fourth slot, and five
    // ranks of its three basics, six ranks in all.
    let world = replay.game();
    let units = MatchUnits::of(world);
    let ranks = [0, 1, 2, 3, 4, 5].map(|player_slot| {
        let entity = world.entity_of(units.hero(player_slot)).unwrap();
        let slots = world.get::<ActionSlots>(entity).unwrap();
        let rank = |slot| Rank::count(slots.slot(slot).unwrap().rank);
        [rank(3), (0..=3).map(rank).sum()]
    });
    assert_eq!(ranks, [[1, 6]; 6]);
}

#[test]
fn a_3v3_logs_packages_are_found_in_the_store_by_its_terms() {
    // The 3v3, a mode of packages it depends on: the store gives the packages its log's terms
    // name, as the verifier's binary finds them, and a replay of them starts.
    let moba = Moba3v3::load();
    let mut fixed = moba.start();
    fixed.end();
    let decoded = SessionLog::decode(&encoded(fixed.game().session().log())).unwrap();
    let named = from_store(&decoded);
    assert_eq!(
        named.manifest().header.name,
        moba.packages().manifest().header.name
    );
    assert!(!decoded.header().terms.dependencies.is_empty());
    assert!(Replay::of(decoded, &named).is_ok());
}

/// The hero walks 1 m along x from its spawn, (0, −2), into the reach of the east tower.
const INTO_REACH: Sent = Sent {
    arrives: 0,
    stamp: 0,
    x: 1,
    z: -2,
    applied: Tick::new(0),
};

/// What a tick left: the attack target of the towers, units 0 and 1, and of the creeps, 3 to 6;
/// the hero's health; and how many projectiles fly.
#[derive(Debug, PartialEq, Eq)]
struct Seen {
    targets: [Option<u64>; 6],
    hero_health: i64,
    projectiles: usize,
}

impl Seen {
    fn of(game: &Match) -> Self {
        let index = game.resource::<EntityIndex>();
        let entity = |id: u64| index.iter().find(|(unit, _)| unit.get() == id).unwrap().1;
        let targets = [0, 1, 3, 4, 5, 6].map(|id| {
            let progress = game.entity(entity(id)).get::<ActionProgress>().unwrap();
            progress
                .attack_target()
                .and_then(AttackAim::unit)
                .map(StableId::get)
        });
        let hero = game.entity(entity(2)).get::<Life>().unwrap();
        let projectiles = index
            .iter()
            .filter(|&(_, entity)| game.entity(entity).contains::<Projectile>())
            .count();
        Self {
            targets,
            hero_health: hero.current().round(),
            projectiles,
        }
    }
}

#[test]
fn scripted_creeps_and_towers_replay_to_the_same_hashes() {
    let Run { fixed, trail } = run(&[&INTO_REACH], 72);
    let decoded = SessionLog::decode(&encoded(fixed.game().session().log())).unwrap();
    let named = from_store(&decoded);
    let mut replay = Replay::of(decoded, &named).unwrap();
    let mut replayed = HashTrail::default();
    let mut seen = Vec::new();
    while replay.run_tick().unwrap() {
        replayed.record(replay.game());
        seen.push(Seen::of(replay.game()));
    }
    trail.assert_same(&replayed);

    // Ids: the map's towers, 0 at (−8, −3) on the west team and 1 at (8, −3) on the east, then the
    // hero 2, which the mode spawns as the match starts, then the first wave, at the end of tick
    // 0: the west creeps 3 and 4 at x = −16, and the east's 5 and 6 at x = 16. Every unit thinks
    // every 8 ticks, in the ticks that leave its id. Bodies: the towers 0.9 m, the hero 0.5 m, a
    // creep 0.35 m; a range counts from the edge of each body.
    //
    // The hero walks ¼ m a tick from (0, −2) in tick 0 and stands at (1, −2) from tick 3. Tower 1
    // takes the nearest hero that 6.25 m from the edge of its body reaches, 6.25 + 0.9 + 0.5 =
    // 7.65 m between centers: in tick 1 the hero at 0.25 is √(7.75² + 1) ≈ 7.81 m away, beyond; in
    // tick 9, at 1, √(7² + 1) ≈ 7.07 m, within: no creep is in reach, so it takes the hero. Its
    // weapon's reach is the same 7.65 m, so its attacks start in ticks 9 and 46, and fire 5 ticks
    // later, from (8, −3), at the hero 7.07 m away. A projectile of no width flies 12 m/s ÷ 30,
    // 0.4 m rounded down to 6710886 / 2²⁴ m, from the tick after it fires, and hits when it comes
    // within the hero's 0.5 m: 16 steps leave 7.07 − 6.4 ≈ 0.67 m, 17 leave 0.27 m, so the 17th
    // hits, in ticks 31 and 68, for 150 each.
    //
    // The east creeps walk ⅛ m a tick from tick 1, where their bodies, both at 15.875, part to
    // 15.525 and 16.225; each thinks in tick t where the tick before left it, and takes the hero
    // that its 6 m aggro range reaches from its edge, 6 + 0.35 + 0.5 = 6.85 m between centers.
    // Creep 5 thinks in tick 69 at 15.525 − 67/8 ≈ 7.15, √(6.15² + 2²) ≈ 6.47 m from the hero,
    // within, and in tick 61 at 8.15, √(7.15² + 4) ≈ 7.42 m, beyond: it takes the hero in tick 69.
    // Creep 6 thinks in tick 70 at 16.225 − 68/8 = 7.725, √(6.725² + 4) ≈ 7.02 m, beyond: it takes
    // no one. The west creeps are 15 m from the east's, and tower 0 is 15.5 m from them: none of
    // them takes a target.
    let expected: Vec<_> = (0..72)
        .map(|tick| {
            let hero = Some(2);
            let from = |first: u64| (tick >= first).then_some(()).and(hero);
            let hero_health = match tick {
                ..31 => 600,
                31..68 => 450,
                _ => 300,
            };
            let projectiles = usize::from((14..31).contains(&tick) || (51..68).contains(&tick));
            Seen {
                targets: [None, from(9), None, None, from(69), None],
                hero_health,
                projectiles,
            }
        })
        .collect();
    assert_eq!(seen, expected);
}

pub(super) fn encoded(log: &SessionLog) -> Vec<u8> {
    let mut bytes = Vec::new();
    log.encode(&mut bytes);
    bytes
}

/// The directory of the log a match writes and the binary's test reads.
const VERIFIER_FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");

#[test]
fn the_verifiers_fixture_is_the_log_and_snapshot_its_match_writes() {
    let mut snapshot = Vec::new();
    let Run { fixed, .. } = checkpointed(&mut snapshot, None, None);
    let fixtures = Path::new(VERIFIER_FIXTURES);
    let log = encoded(fixed.game().session().log());
    PinnedFile::new(&fixtures.join("headless.campfire-log")).pin(&log, SessionLog::MAX_FILE_LEN);
    let at = fixtures.join("headless.snapshot");
    PinnedFile::new(&at).pin(&snapshot, StateRegistry::MAX_SNAPSHOT_LEN);
}

#[test]
fn a_log_replays_only_with_its_seed_its_release_and_its_packages() {
    let _log = LogCheck::start();
    let store = store();
    let session = session();
    assert!(matches!(
        refusal(&session.log(), &store),
        Some(VerifyError::Start(StartError::Seed(SeedError::NotRevealed)))
    ));
    assert!(matches!(
        Session::start_match(
            SessionSource::check(UncheckedSource {
                log: session.log(),
                seeds: ServerSeeds::new(0, ServerSeed::new([8; 32])),
                packages: &packages(),
                signer: None,
            })
            .unwrap()
        ),
        Err(StartError::Seed(SeedError::WrongSeed))
    ));

    // Each change to the terms, the log revealed, and the error the verifier refuses it with.
    let other = |change: fn(&mut SessionTerms)| {
        let mut terms = session.terms().clone();
        change(&mut terms);
        let mut log = SessionLog::new(session.header(terms)).unwrap();
        log.reveal_seed(session.seed(0));
        refusal(&log, &store)
    };
    let refused = [
        other(|terms| terms.release = Version::new(0, 0, 9)),
        // Another release first: its packages need not read in this one.
        other(|terms| {
            terms.release = Version::new(0, 0, 9);
            terms.mode = PackageFingerprint::new([0; 32]);
        }),
        other(|terms| terms.mode = PackageFingerprint::new([0; 32])),
        other(|terms| terms.dependencies[0] = PackageFingerprint::new([0; 32])),
        other(|terms| terms.dependencies.clear()),
        other(|terms| terms.tick_hz = NonZeroU32::new(60).unwrap()),
    ];
    assert!(
        matches!(
            &refused,
            [
                Some(VerifyError::Release(TermsError::OtherRelease(release))),
                Some(VerifyError::Release(TermsError::OtherRelease(_))),
                Some(VerifyError::Packages(StoreError::UnknownMode)),
                Some(VerifyError::Packages(StoreError::MissingDependency(dependency))),
                Some(VerifyError::Packages(StoreError::DependencyCount)),
                Some(VerifyError::Start(StartError::Terms(TermsError::TickRate(hz)))),
            ] if *release == Version::new(0, 0, 9) && dependency == "hero-runner" && hz.get() == 60
        ),
        "{refused:?}"
    );

    // Three slots, the session's player and two open, and the lane's two teams player slot one
    // each.
    let mut terms = session.terms().clone();
    terms.player_slots.extend([PlayerSlotPlan::Open; 2]);
    let mut log = SessionLog::new(session.header(terms)).unwrap();
    log.reveal_seed(session.seed(0));
    let refused = refusal(&log, &store);
    assert!(
        matches!(
            refused,
            Some(VerifyError::Start(StartError::Terms(
                TermsError::PlayerSlots {
                    player_slots: 3,
                    most: 2
                }
            )))
        ),
        "{refused:?}"
    );

    // A lane mode whose `on_match_start` throws: the session does not start.
    let start_throws = Edit::Replace(
        "fn on_match_start(ctx) {\n",
        "fn on_match_start(ctx) {\n    throw \"no start\";\n",
    );
    let thrown = FixedSession::new(
        PackageTree::of(TestMode::Lane)
            .edit("modes/lane/scripts/mode.rhai", start_throws)
            .packages(),
        1,
    );
    let refused = Session::start_match(
        SessionSource::check(UncheckedSource {
            log: thrown.log(),
            seeds: thrown.seeds(),
            packages: thrown.packages(),
            signer: None,
        })
        .unwrap(),
    )
    .err();
    let Some(refused @ StartError::MatchStart(_)) = refused else {
        panic!("{refused:?}");
    };
    assert_eq!(
        ErrorReport::of(&refused).to_string(),
        r#"the mode's start failed: script call raised "no start""#
    );
}

#[test]
fn each_step_a_log_file_fails_at_is_its_own_case() {
    let mut snapshot = Vec::new();
    let Run { fixed, trail } = checkpointed(&mut snapshot, None, None);
    let test_dir = TestDir::new();
    test_dir.write("match.log", encoded(fixed.game().session().log()));
    let packages = PackageDir::workspace("");
    let verify = |packages: &Path, log: &str, snapshots: Option<&str>| {
        let snapshots = snapshots.map(|dir| test_dir.path(dir));
        verify_file(packages, &test_dir.path(log), snapshots.as_deref())
    };
    // A directory of packages that is not there; one that holds none of the log's mode.
    let none = test_dir.path("none");
    assert!(matches!(
        verify(&none, "match.log", None),
        Err(VerifyError::Store(_))
    ));
    test_dir.create_dir("empty");
    assert!(matches!(
        verify(&test_dir.path("empty"), "match.log", None),
        Err(VerifyError::Packages(_))
    ));
    // A log that is not there, and bytes that are no log.
    assert!(matches!(
        verify(&packages, "none.log", None),
        Err(VerifyError::ReadLog(PathError {
            error: ReadError::Missing,
            ..
        }))
    ));
    test_dir.write("bad.log", "no log");
    assert!(matches!(
        verify(&packages, "bad.log", None),
        Err(VerifyError::Decode(_))
    ));
    // Its checkpoint's snapshot not there, then other bytes under its name.
    test_dir.create_dir("snapshots");
    assert!(matches!(
        verify(&packages, "match.log", Some("snapshots")),
        Err(VerifyError::ReadSnapshot(PathError {
            error: ReadError::Missing,
            ..
        }))
    ));
    let named = format!("snapshots/{}", SnapshotFingerprint::of(&snapshot));
    test_dir.write(&named, "other");
    assert!(matches!(
        verify(&packages, "match.log", Some("snapshots")),
        Err(VerifyError::Snapshot(SnapshotCheckError::Fingerprint))
    ));
    // The file from the checkpoint on, with no snapshot, and with the other bytes under the
    // snapshot's name: it starts from the snapshot alone, which it needs, and checks.
    let mut cut = Vec::new();
    fixed.game().session().log().encode_from(1, &mut cut);
    test_dir.write("cut.log", &cut);
    assert!(matches!(
        verify(&packages, "cut.log", None),
        Err(VerifyError::MissingSnapshot { segment: 1 })
    ));
    assert!(matches!(
        verify(&packages, "cut.log", Some("snapshots")),
        Err(VerifyError::Resume(ResumeError::Snapshot(
            SnapshotCheckError::Fingerprint
        )))
    ));
    // A checkpoint whose state its replay does not reach.
    let forged = StateHash::new([7; 32]);
    let Run { fixed: forged, .. } = checkpointed(&mut Vec::new(), Some(forged), None);
    test_dir.write("forged.log", encoded(forged.game().session().log()));
    assert!(matches!(
        verify(&packages, "forged.log", None),
        Err(VerifyError::Replay(ReplayError::Checkpoint { .. }))
    ));
    // With its own snapshot, the file verifies to the match's last state, and so does the one
    // from the checkpoint on.
    test_dir.write(&named, &snapshot);
    let hash = verify(&packages, "match.log", Some("snapshots")).unwrap();
    assert_eq!(Some(&hash), trail.totals().last());
    let hash = verify(&packages, "cut.log", Some("snapshots")).unwrap();
    assert_eq!(Some(&hash), trail.totals().last());
}
