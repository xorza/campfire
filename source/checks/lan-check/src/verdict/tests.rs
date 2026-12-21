use std::env;
use std::num::{NonZeroU32, NonZeroU64};
use std::path::PathBuf;
use std::process::{Command, Stdio};

use campfire_codec::Json;
use campfire_common::{PackageFingerprint, StateHash, Version};
use campfire_host::SessionEnd;
use campfire_net_core::TlsKey;
use campfire_protocol::internals::TestKey;
use campfire_protocol::{InputSeq, ListingFields, ServerListing, SessionId};
use campfire_vitals::HistogramSummary;

use super::*;

fn logged(player_slot: u32, stamp: u64, tick: u64) -> AppliedInput {
    AppliedInput {
        player_slot: PlayerSlot::new(player_slot),
        stamp: Tick::new(stamp),
        tick: Tick::new(tick),
    }
}

/// The messages of `sent`, by stamp, of the bot of `player_slot`, its first input at seq 0.
fn orders_sent(player_slot: Option<u32>, sent: &[(u64, usize)]) -> Vec<OrdersSent> {
    let mut seq = 0;
    sent.iter()
        .map(|&(stamp, orders)| {
            let message = OrdersSent {
                player_slot: PlayerSlot::new(player_slot.unwrap_or(0)),
                seq: InputSeq::new(seq),
                stamp: Tick::new(stamp),
                orders,
            };
            seq += u64::try_from(orders).unwrap();
            message
        })
        .collect()
}

/// The process of bot `index`, of a script of 2 orders, which started in `player_slot` and sent and
/// kept `sent`, by stamp, and ran to its end.
fn bot(index: usize, player_slot: Option<u32>, sent: &[(u64, usize)]) -> BotEvents {
    BotEvents {
        bot: index,
        started: player_slot.map(|player_slot| MatchStarted {
            player_slot: PlayerSlot::new(player_slot),
            start_tick: 5,
        }),
        sent: orders_sent(player_slot, sent),
        kept: orders_sent(player_slot, sent),
        scripted: 2,
        whole: true,
    }
}

/// The outcome of a process that failed: this test binary, given an option it refuses, which it
/// exits from with a failure, as std describes it on each OS.
fn failed() -> ProcessOutcome {
    let status = Command::new(env::current_exe().unwrap())
        .arg("--no-such-option")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .unwrap();
    let outcome = ProcessOutcome::of(status);
    assert!(matches!(outcome, ProcessOutcome::Failed(_)), "{outcome}");
    outcome
}

fn found(verdict: &Verdict) -> Vec<CheckFailure> {
    verdict.failures().cloned().collect()
}

fn hash(byte: &str) -> StateHash {
    byte.repeat(32).parse().unwrap()
}

fn written(state_hash: StateHash) -> SessionWritten {
    SessionWritten {
        session: SessionId::new([1; 32]),
        end: SessionEnd::PlayersLeft,
        file: PathBuf::from("s.campfire-log"),
        hash: state_hash,
    }
}

fn verified(state_hash: StateHash) -> Verified {
    Verified {
        file: PathBuf::from("s.campfire-log"),
        hash: state_hash,
    }
}

#[test]
fn a_match_passes_when_every_order_lands_in_its_stamp_tick_or_as_it_came_late() {
    // Bot 0 sends its 2 orders in one message at tick 20; bot 1 one each at 20 and 50; the
    // server logs all 4, in any order, each in its stamp tick but bot 1's at 50, which it read
    // only as tick 56 came next, and placed there.
    let listening = Listening {
        address: "0.0.0.0:4433".parse().unwrap(),
        tls_key: TlsKey::new([7; 32]),
        server_key: TestKey::server_signer().public_key(),
        tick_hz: NonZeroU32::new(30).unwrap(),
        join: String::new(),
    };
    let listing = |phase| {
        let fields = ListingFields {
            session_id: SessionId::new([1; 32]),
            address: listening.address,
            tls_key: listening.tls_key,
            tick_hz: listening.tick_hz,
            release: Version::new(0, 1, 0),
            mode: PackageFingerprint::new([2; 32]),
            map: "lane".parse().unwrap(),
            player_slots: 2,
            open: 0,
            phase,
            roster: Vec::new(),
        };
        ServerListing::sign(&TestKey::server_signer(), &fields, TestKey::NOW)
    };
    let listed = SessionListings {
        joined_by: Some(listing(ListingPhase::Waiting)),
        last: Some(listing(ListingPhase::Ended)),
    };
    let mut verdict = Verdict::default();
    verdict.listened(std::slice::from_ref(&listening), &listed);
    verdict.applied(&[
        input_logged(1, 20, 20, 18),
        input_logged(0, 20, 20, 20),
        input_logged(0, 20, 20, 20),
        input_logged(1, 50, 56, 56),
    ]);
    verdict.orders(
        &[
            logged(1, 20, 20),
            logged(0, 20, 20),
            logged(0, 20, 20),
            logged(1, 50, 56),
        ],
        &[
            bot(0, Some(0), &[(20, 2)]),
            bot(1, Some(1), &[(20, 1), (50, 1)]),
        ],
    );
    verdict.hash(
        SessionKind::Lan,
        Some(&written(hash("aa"))),
        Some(&verified(hash("aa"))),
    );
    verdict.process(
        Process::Server,
        ProcessOutcome::Succeeded,
        &ProcessLog::empty(Process::Server),
    );
    assert_eq!(found(&verdict), []);
    // A listing of another join, the session's last listing not its end's, and no listing.
    let elsewhere = Listening {
        tick_hz: NonZeroU32::new(60).unwrap(),
        ..listening.clone()
    };
    let mut verdict = Verdict::default();
    let playing = SessionListings {
        last: Some(listing(ListingPhase::Playing)),
        ..listed
    };
    verdict.listened(&[elsewhere], &playing);
    verdict.listened(&[listening], &SessionListings::default());
    assert_eq!(
        found(&verdict),
        [
            CheckFailure::ListedElsewhere,
            CheckFailure::NotUnlisted {
                last: Some(ListingPhase::Playing)
            },
            CheckFailure::NeverListed,
            CheckFailure::NotUnlisted { last: None },
        ]
    );
}

#[test]
fn a_match_fails_by_each_flaw_it_has() {
    // No listening; player slot 0's input stamped 20, read in time, applied in 21; its input
    // stamped 30, read late as tick 33 came next, applied in 36, past that tick; its input
    // stamped 40 applied as it was read, in 38, before its stamp; of the 2 inputs bot 0 sent at
    // 50, the server logged 1; bot 0 sent 5 of its 2 orders; bot 1 never started; the
    // verifier's hash differs.
    let mut verdict = Verdict::default();
    verdict.listened(&[], &SessionListings::default());
    verdict.applied(&[
        input_logged(0, 20, 21, 19),
        input_logged(0, 30, 36, 33),
        input_logged(0, 40, 38, 38),
        input_logged(0, 50, 50, 49),
    ]);
    verdict.orders(
        &[
            logged(0, 20, 21),
            logged(0, 30, 36),
            logged(0, 40, 38),
            logged(0, 50, 50),
        ],
        &[
            bot(0, Some(0), &[(20, 1), (30, 1), (40, 1), (50, 2)]),
            bot(1, None, &[]),
        ],
    );
    verdict.hash(
        SessionKind::Lan,
        Some(&written(hash("aa"))),
        Some(&verified(hash("bb"))),
    );
    let player_slot = PlayerSlot::new(0);
    assert_eq!(
        found(&verdict),
        [
            CheckFailure::NeverListened,
            CheckFailure::NotUnlisted { last: None },
            CheckFailure::Moved {
                player_slot,
                stamp: Tick::new(20),
                tick: Tick::new(21),
                next_tick: Tick::new(19)
            },
            CheckFailure::Moved {
                player_slot,
                stamp: Tick::new(30),
                tick: Tick::new(36),
                next_tick: Tick::new(33)
            },
            CheckFailure::Moved {
                player_slot,
                stamp: Tick::new(40),
                tick: Tick::new(38),
                next_tick: Tick::new(38)
            },
            CheckFailure::OrderCount {
                bot: 0,
                sent: 5,
                scripted: 2
            },
            CheckFailure::NoPlayerSlot { bot: 1 },
            CheckFailure::Unlogged {
                player_slot,
                stamp: Tick::new(50),
                sent: 2,
                logged: 1
            },
            CheckFailure::OtherHash {
                session: SessionKind::Lan,
                host: hash("aa"),
                verifier: hash("bb")
            },
        ]
    );
    // Without the session log there is nothing to verify; with it and no verifier's hash,
    // the log did not verify.
    let mut verdict = Verdict::default();
    let lan = SessionKind::Lan;
    verdict.hash(lan, None, Some(&verified(hash("aa"))));
    verdict.hash(lan, Some(&written(hash("aa"))), None);
    let no_log = CheckFailure::NoLog { session: lan };
    assert_eq!(
        found(&verdict),
        [no_log.clone(), CheckFailure::NotVerified { session: lan }]
    );
    // Neither follows from a verifier that failed but the first; both follow from a server
    // that overran, which alone the verdict names.
    let empty = |process| ProcessLog::empty(process);
    let failed = failed();
    verdict.process(Process::Verifier, failed, &empty(Process::Verifier));
    let verifier_failed = CheckFailure::Ended {
        process: Process::Verifier,
        outcome: failed,
    };
    assert_eq!(found(&verdict), [no_log, verifier_failed.clone()]);
    // The server that writes the log is the one the check started again.
    let again = Process::ServerAgain;
    verdict.process(again, ProcessOutcome::Overran, &empty(again));
    let server_overran = CheckFailure::Ended {
        process: again,
        outcome: ProcessOutcome::Overran,
    };
    assert_eq!(found(&verdict), [verifier_failed, server_overran]);
}

#[test]
fn the_impostor_and_each_process_fail_by_their_own_flaws() {
    // The impostor must exit with failure and say why, the server's key; one that succeeded or
    // overran, stayed silent, or lost its link by another cause, fails the check.
    let failed = failed();
    let lost = |cause| LinkLost { cause };
    let mut verdict = Verdict::default();
    verdict.impostor(
        failed,
        &[lost(LinkLossCause::Link(UnlinkReason::WrongTlsKey))],
    );
    assert_eq!(found(&verdict), []);
    let timed_out = LinkLossCause::Link(UnlinkReason::TimedOut);
    let mut verdict = Verdict::default();
    verdict.impostor(failed, &[lost(timed_out)]);
    assert_eq!(
        found(&verdict),
        [CheckFailure::ImpostorNotWrongKey { cause: timed_out }]
    );
    for outcome in [
        ProcessOutcome::Succeeded,
        ProcessOutcome::Overran,
        ProcessOutcome::NotStarted,
    ] {
        let mut verdict = Verdict::default();
        verdict.impostor(outcome, &[]);
        assert_eq!(
            found(&verdict),
            [
                CheckFailure::ImpostorNotRefused { outcome },
                CheckFailure::ImpostorSilent
            ],
            "{outcome:?}"
        );
    }
    // A process that did not end with success fails, and so does each warning or error it
    // logged, and each bound near its end, at Info; other lines below a warning do not, nor do a
    // slow sync of its journal and its discarded inputs, but a line of their message whose fields
    // do not read as theirs does. Its last sample of its vitals is kept, not the one before it.
    let near = r#"{"message":"a bound's peak passed three quarters of it","bound":"\"JournalBehind\"","peak":7,"limit":8}"#;
    let slow = format!(
        r#"{{"message":"{}","took_ns":1500000000}}"#,
        JournalSyncSlow::MESSAGE
    );
    let discarded = format!(
        r#"{{"message":"{}","player_slot":1,"count":2}}"#,
        InputsDiscarded::MESSAGE
    );
    let unread = format!(
        r#"{{"message":"{}","took_ns":"soon"}}"#,
        JournalSyncSlow::MESSAGE
    );
    let text = [
        r#"{"level":"INFO","target":"a","fields":{"message":"fine"}}"#,
        r#"{"level":"WARN","target":"campfire_session::lobby","fields":{"message":"refused a join"}}"#,
        &format!(r#"{{"level":"WARN","target":"campfire_host","fields":{slow}}}"#),
        &format!(r#"{{"level":"WARN","target":"campfire_host","fields":{discarded}}}"#),
        &format!(r#"{{"level":"WARN","target":"campfire_host","fields":{unread}}}"#),
        r#"{"level":"INFO","target":"campfire_vitals","fields":{"message":"m","sample":"1"}}"#,
        &format!(r#"{{"level":"INFO","target":"campfire_host","fields":{near}}}"#),
        r#"{"level":"INFO","target":"campfire_vitals","fields":{"message":"m","sample":"2"}}"#,
        "",
    ]
    .join("\n");
    let log = ProcessLog::parse(Process::Server, text.as_bytes()).unwrap();
    let mut verdict = Verdict::default();
    verdict.process(Process::Server, ProcessOutcome::Overran, &log);
    assert_eq!(
        found(&verdict),
        [
            CheckFailure::Ended {
                process: Process::Server,
                outcome: ProcessOutcome::Overran
            },
            CheckFailure::Warned {
                process: Process::Server,
                level: LogLevel::Warn,
                target: "campfire_session::lobby".to_owned(),
                fields: Json::parse(r#"{"message":"refused a join"}"#).unwrap(),
            },
            CheckFailure::Warned {
                process: Process::Server,
                level: LogLevel::Warn,
                target: "campfire_host".to_owned(),
                fields: Json::parse(&unread).unwrap(),
            },
            CheckFailure::NearBound {
                process: Process::Server,
                fields: Json::parse(near).unwrap(),
            },
        ]
    );
    assert_eq!(
        verdict.samples(),
        [LastSample {
            process: Process::Server,
            fields: Json::parse(r#"{"message":"m","sample":"2"}"#).unwrap(),
        }]
    );
}

/// The server's samples of its inputs, each of `late` late inputs, none for zero.
fn sampled(late: &[u64]) -> Vec<VitalsSampled<ServerVitals>> {
    late.iter()
        .map(|&count| {
            let mut sample = ServerVitals::default();
            sample.inputs.late_ticks = NonZeroU64::new(count).map(|count| HistogramSummary {
                count,
                median: 1,
                p99: 1,
                max: 1,
            });
            VitalsSampled { sample }
        })
        .collect()
}

/// The input of `player_slot` stamped `stamp` that took effect in `tick`, read as `next_tick` came
/// next.
fn input_logged(player_slot: u32, stamp: u64, tick: u64, next_tick: u64) -> InputLogged {
    InputLogged {
        player_slot: PlayerSlot::new(player_slot),
        seq: InputSeq::new(0),
        stamp: Tick::new(stamp),
        tick: Tick::new(tick),
        next_tick: Tick::new(next_tick),
    }
}

#[test]
fn a_host_counts_each_late_input_it_logged_in_its_vitals() {
    // Of three inputs, those stamped 4 and 6 took effect a tick and two late: two late inputs,
    // which samples of 0, 1 and 1 count.
    let logged = [
        input_logged(1, 4, 5, 5),
        input_logged(1, 5, 5, 3),
        input_logged(1, 6, 8, 8),
    ];
    let lan = SessionKind::Lan;
    let mut verdict = Verdict::default();
    verdict.late_inputs(lan, &logged, &sampled(&[0, 1, 1]));
    assert_eq!(found(&verdict), []);
    // A count of one less, or one more, fails, and so does no sample at all.
    verdict.late_inputs(lan, &logged, &sampled(&[1]));
    verdict.late_inputs(lan, &logged, &sampled(&[3]));
    verdict.late_inputs(lan, &logged, &[]);
    assert_eq!(
        found(&verdict),
        [
            CheckFailure::LateInputs {
                session: lan,
                logged: 2,
                counted: 1
            },
            CheckFailure::LateInputs {
                session: lan,
                logged: 2,
                counted: 3
            },
            CheckFailure::NoVitals { session: lan },
        ]
    );
    // With its host's failure, the missing samples follow from it.
    verdict.process(
        lan.host(),
        ProcessOutcome::Overran,
        &ProcessLog::empty(lan.host()),
    );
    assert!(!found(&verdict).contains(&CheckFailure::NoVitals { session: lan }));
}

#[test]
fn a_bot_the_check_stops_and_starts_again_counts_its_orders_once_across_both() {
    // Bot 1's first process sent 1 order, stamped 20, before the check stopped it; started
    // again, it sent both of its script's late, stamped 40. The server logged all 3, and the
    // first process sent fewer than its script with no failure.
    let stopped = BotEvents {
        whole: false,
        ..bot(1, Some(1), &[(20, 1)])
    };
    let again = bot(1, Some(1), &[(40, 2)]);
    let mut verdict = Verdict::default();
    verdict.orders(
        &[logged(1, 20, 20), logged(1, 40, 40), logged(1, 40, 40)],
        &[stopped, again],
    );
    let empty = ProcessLog::empty(Process::Bot(1));
    verdict.stopped(Process::Bot(1), ProcessOutcome::Stopped, &empty);
    assert_eq!(found(&verdict), []);
    // One that ended before the check stopped it fails.
    verdict.stopped(Process::Bot(1), ProcessOutcome::Succeeded, &empty);
    assert_eq!(
        found(&verdict),
        [CheckFailure::NotStopped {
            process: Process::Bot(1),
            outcome: ProcessOutcome::Succeeded
        }]
    );

    // The local session's missing log follows from its client's failure alone, not the LAN
    // server's.
    let local = SessionKind::Local;
    let mut verdict = Verdict::default();
    verdict.hash(local, None, None);
    let empty = ProcessLog::empty(Process::Server);
    verdict.process(Process::Server, ProcessOutcome::Overran, &empty);
    let server_overran = CheckFailure::Ended {
        process: Process::Server,
        outcome: ProcessOutcome::Overran,
    };
    assert_eq!(
        found(&verdict),
        [
            CheckFailure::NoLog { session: local },
            server_overran.clone()
        ]
    );
    let empty = ProcessLog::empty(Process::Local);
    verdict.process(Process::Local, ProcessOutcome::Overran, &empty);
    let local_overran = CheckFailure::Ended {
        process: Process::Local,
        outcome: ProcessOutcome::Overran,
    };
    assert_eq!(found(&verdict), [server_overran, local_overran]);
}
