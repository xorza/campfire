use std::iter;
use std::num::NonZeroU32;

use blake3::Hasher;
use campfire_codec::{Binary, BinaryError};
use campfire_common::{
    AfterLeave, MapName, PackageFingerprint, SegmentSeed, StateHash, Ticks, Version,
};
use campfire_threads::Parallel;
use secp256k1::{Keypair, XOnlyPublicKey};

use super::*;

use crate::checkpoint::error::CheckpointDecodeError;
use crate::checkpoint::log_carry::{CarriedInput, CarriedPlayerSlot, LogCarry};
use crate::delegation::Delegation;
use crate::delegation::DelegationTerms;
use crate::delegation::error::{DelegationError, ScopeError};
use crate::delegation::seed_contribution::SeedContribution;
use crate::harness::test_key::TestKey;
use crate::input_hash::InputHash;
use crate::input_rules::InputRules;
use crate::input_seq::InputSeq;
use crate::player_input::PlayerInput;
use crate::player_slot_change::PlayerSlotChangeKind;
use crate::player_slot_change::Taken;
use crate::player_slot_plan::PlayerSlotPlan;
use crate::seed_chain::SeedChain;
use crate::seed_chain::segment_count::SegmentCount;
use crate::server_input::error::ServerInputDecodeError;
use crate::server_input::{LeaveReason, PlacedInput, ServerInput};
use crate::session_log::durable_head::DurableHead;
use crate::session_log::error::{
    CarryFlaw, CheckpointError, InputError, JournalReplayError, LogError, LogLoadError,
    PublishError, PublishWriteError, ResultError, ServerInputError, WalkStopped,
};
use crate::session_log::file::{LOG_TAG, PACKET_ENTRY};
use crate::session_log::journal::journal_frames::internals::JournalRecords;
use crate::session_log::journal::tests::MemorySink;
use crate::session_log::journal_replay::ReplayedJournal;
use crate::session_log::journal_shape::JournalShape;
use crate::session_log::player_packet::PlayerPacket;
use crate::session_result::{Outcome, SessionResult};
use crate::session_terms::SessionTerms;
use crate::signature::Signature;
use crate::signed::InSession;
use crate::snapshot_fingerprint::SnapshotFingerprint;
use crate::spill::Spill;
use crate::stamp_count::StampCount;

const MAX_LEAD: u64 = 2;
const MAX_PAYLOAD_LEN: u32 = 4;
const MAX_INPUTS_PER_TICK: u32 = 2;
/// Above 127, so its varint takes two bytes.
const TICK_HZ: NonZeroU32 = NonZeroU32::new(300).unwrap();
/// Two segments: the root `[5; 32]` is segment 1's seed, and its hash segment 0's.
const SEED_CHAIN: SeedChain = SeedChain::new([5; 32], SegmentCount::new(2).unwrap());
const CONTRIBUTIONS: [[u8; 32]; 2] = [[6; 32], [7; 32]];
const RELEASE: Version = Version::new(0, 1, 0);
/// What the terms carry of the visibility, which the protocol does not read.
const VISIBILITY: [u8; 3] = [7, 0, 1];
const MODE: PackageFingerprint = PackageFingerprint::new([51; 32]);
const DEPENDENCIES: [PackageFingerprint; 2] = [
    PackageFingerprint::new([52; 32]),
    PackageFingerprint::new([53; 32]),
];

/// An x-only key of the bytes `[byte; 32]`, which must be the x of a point on the curve.
fn x_only(byte: u8) -> XOnlyPublicKey {
    XOnlyPublicKey::from_byte_array([byte; 32]).unwrap()
}

fn server_key() -> XOnlyPublicKey {
    TestKey::server().x_only_public_key().0
}

/// Player `player_slot`'s session key.
fn session_key(player_slot: u32) -> Keypair {
    TestKey::of(u8::try_from(21 + player_slot).unwrap())
}

/// Player `player_slot`'s delegation of their session key in this session, with `change` applied to
/// its terms.
fn delegation_with(player_slot: u32, change: impl FnOnce(&mut DelegationTerms)) -> Delegation {
    let mut terms = DelegationTerms {
        session_key: session_key(player_slot).x_only_public_key().0,
        server_key: server_key(),
        session_id: session_id(),
        seed_contribution: SeedContribution::new(CONTRIBUTIONS[player_slot as usize]),
        expiration: TestKey::NOW + 86_400,
        name: None,
    };
    change(&mut terms);
    let main_key = TestKey::of(u8::try_from(11 + player_slot).unwrap());
    TestKey::delegation(main_key, &terms)
}

fn terms() -> SessionTerms {
    SessionTerms {
        server_key: server_key(),
        tick_hz: TICK_HZ,
        inputs: InputRules {
            max_lead: Ticks::new(MAX_LEAD),
            max_payload_len: MAX_PAYLOAD_LEN,
            max_per_tick: MAX_INPUTS_PER_TICK,
        },
        seed_commitment: SEED_CHAIN.commitment(),
        release: RELEASE,
        mode: MODE,
        map: MapName::parse("lane").unwrap(),
        dependencies: DEPENDENCIES.to_vec(),
        player_slots: vec![PlayerSlotPlan::Player; 2],
        visibility: VISIBILITY.to_vec(),
        options: vec![2, 0],
        player_slot_picks: vec![1, 255],
        teams: vec![255, 0],
    }
}

fn session_id() -> SessionId {
    terms().session_id()
}

fn delegation(player_slot: u32) -> Delegation {
    delegation_with(player_slot, |_| ())
}

/// The first segment's server seed, which the log reveals.
fn server_seed() -> ServerSeed {
    SEED_CHAIN.seed(0)
}

fn root(player_slot: u32) -> InputHash {
    delegation(player_slot).chain_root()
}

fn header() -> SessionHeader {
    SessionHeader {
        terms: terms(),
        player_slots: (0..2)
            .map(|player_slot| PlayerSlotStart::player(delegation(player_slot)))
            .collect(),
    }
}

/// A packet as a player sends it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Sent<'a> {
    inputs: Vec<PlayerInput<'a>>,
    signature: Signature,
}

impl Sent<'_> {
    /// Records the packet into `log`, as the server does when it arrives.
    fn submit(&self, log: &mut SessionLog, applied: &mut Vec<Tick>) -> Result<(), InputError> {
        self.submit_to(log, applied, None)
    }

    /// Records the packet into `log` as `submit` does, its record into `journal`.
    fn submit_to(
        &self,
        log: &mut SessionLog,
        applied: &mut Vec<Tick>,
        journal: Option<&mut Journal>,
    ) -> Result<(), InputError> {
        let inputs = self.inputs.iter().map(|input| (input.stamp, input.payload));
        let packet = PlayerPacket {
            player_slot: self.player_slot(),
            inputs,
            signature: &self.signature,
        };
        log.record(packet, applied, journal)
    }

    /// The player slot of its first input, or player slot 0 for a packet of none.
    fn player_slot(&self) -> PlayerSlot {
        self.inputs
            .first()
            .map_or(PlayerSlot::new(0), |input| input.player_slot)
    }
}

/// The file the journal `file` publishes, with the server seed of its log's second segment.
fn published_from(file: &[u8]) -> Result<Vec<u8>, PublishError> {
    let mut out = Vec::new();
    let mut walk = |visit: &mut dyn FnMut(&[u8])| {
        for record in JournalRecords::read(file).unwrap().records() {
            visit(record);
        }
        Ok(())
    };
    let published = JournalShape::read(&mut walk)
        .and_then(|shape| SessionLog::publish(&shape, &mut walk, &SEED_CHAIN.seed(1), &mut out));
    match published {
        Ok(()) => Ok(out),
        Err(PublishWriteError::Journal(error)) => Err(error),
        Err(PublishWriteError::Walk(stopped)) => {
            panic!("a walk of bytes in memory ends: {stopped}")
        }
        Err(PublishWriteError::Write(error)) => panic!("a Vec takes every write: {error}"),
    }
}

/// A new log of `header()`.
fn new_log() -> SessionLog {
    SessionLog::new(header()).unwrap()
}

/// What `chained()` applies in its five ticks: tick 3 takes player 0's g and h before player
/// 1's f, though f arrived first.
fn script_applied() -> PerTick {
    per_tick(&[
        &[(1, b"a")],
        &[(0, b"b"), (0, b"c")],
        &[],
        &[(0, b"g"), (0, b"h"), (1, b"e"), (1, b"f")],
        &[(0, b"m"), (0, b"n")],
    ])
}

/// What the three ticks after `chained_with_tail()`'s five apply: the inputs held for later ticks,
/// and the tail.
fn tail_applied() -> PerTick {
    per_tick(&[&[(1, b"d")], &[(0, b"k"), (1, b"j")], &[(1, b"l")]])
}

/// Inputs as `(player slot, stamp, payload)`; a run of one player slot's inputs within a tick is
/// one packet.
type Sends = &'static [(u32, u64, &'static [u8])];

/// What the players send before each tick, 0 to 4, each player's stamps never back. Player 0
/// sends b, c, g, h, m, n; player 1 sends a, e, f, d, j. Before tick 3, e and f are one
/// packet, g and h another, d a third.
const SCRIPT: [Sends; 5] = [
    &[(1, 0, b"a"), (0, 1, b"b")],
    &[(0, 1, b"c")],
    &[],
    &[
        (1, 0, b"e"),
        (1, 1, b"f"),
        (0, 2, b"g"),
        (0, 2, b"h"),
        (1, 5, b"d"),
        (0, 3, b"m"),
    ],
    &[(0, 4, b"n"), (1, 6, b"j")],
];

/// What the players send after tick 4, which stays unsealed: k applies at 6, l at 7.
const TAIL: Sends = &[(0, 6, b"k"), (1, 7, b"l")];

/// The signed packets the script's players send, grouped by the tick they arrive before.
fn chained() -> Vec<Vec<Sent<'static>>> {
    chain(&SCRIPT)
}

/// The signed packets of `script` then `TAIL`, with the tail as the last group.
fn chained_with_tail() -> Vec<Vec<Sent<'static>>> {
    chain(&[&SCRIPT[..], &[TAIL]].concat())
}

fn chain(script: &[Sends]) -> Vec<Vec<Sent<'static>>> {
    let keys = [0, 1].map(session_key);
    let mut chains =
        [0, 1].map(|player_slot| InputChain::new(PlayerSlot::new(player_slot), root(player_slot)));
    script
        .iter()
        .map(|sends| {
            let mut packets: Vec<Sent<'static>> = Vec::new();
            let mut last_player_slot = None;
            for &(player_slot, stamp, payload) in *sends {
                let chain = &mut chains[player_slot as usize];
                let input = chain.extend(Tick::new(stamp), payload);
                let signature = TestKey::signer(keys[player_slot as usize])
                    .sign(&chain.signed_head(session_id()));
                match packets.last_mut() {
                    Some(packet) if last_player_slot == Some(player_slot) => {
                        packet.inputs.push(input);
                        packet.signature = signature;
                    }
                    _ => packets.push(Sent {
                        inputs: vec![input],
                        signature,
                    }),
                }
                last_player_slot = Some(player_slot);
            }
            packets
        })
        .collect()
}

/// Player `player_slot`'s first packets, `(stamp, payload)` each, chained from the root and signed
/// by the session key of `signer`.
fn resent(
    player_slot: u32,
    packets: &[&[(u64, &'static [u8])]],
    signer: u32,
) -> Vec<Sent<'static>> {
    let mut chain = InputChain::new(PlayerSlot::new(player_slot), root(player_slot));
    packets
        .iter()
        .map(|sends| {
            let inputs = sends
                .iter()
                .map(|&(stamp, payload)| chain.extend(Tick::new(stamp), payload))
                .collect();
            let signature =
                TestKey::signer(session_key(signer)).sign(&chain.signed_head(session_id()));
            Sent { inputs, signature }
        })
        .collect()
}

/// Each tick's applied inputs as `(player slot, payload)`.
type PerTick = Vec<Vec<(u32, Vec<u8>)>>;

fn per_tick(ticks: &[&[(u32, &[u8])]]) -> PerTick {
    ticks
        .iter()
        .map(|inputs| {
            inputs
                .iter()
                .map(|&(player_slot, payload)| (player_slot, payload.to_vec()))
                .collect()
        })
        .collect()
}

#[derive(Debug)]
struct Recorded {
    log: SessionLog,
    applied: PerTick,
}

fn record(header: SessionHeader, ticks: &[Vec<Sent<'_>>]) -> Result<Recorded, LogError> {
    record_into(SessionLog::new(header).unwrap(), ticks)
}

/// Records `ticks` into `log`, sealing after each tick's packets, as the server does live and a
/// verifier does from a published log. The error is the first packet refused, as a log file gives
/// it.
fn record_into(mut log: SessionLog, ticks: &[Vec<Sent<'_>>]) -> Result<Recorded, LogError> {
    let mut outcomes = Vec::new();
    let mut applied = Vec::new();
    for (tick, packets) in (0..).zip(ticks) {
        for packet in packets {
            packet
                .submit(&mut log, &mut outcomes)
                .map_err(|error| LogError::Input {
                    tick: Tick::new(tick),
                    error,
                })?;
        }
        applied.push(seal(&mut log));
    }
    Ok(Recorded { log, applied })
}

/// The applied inputs of the next tick, sealed now, as `(player slot, payload)`.
fn seal(log: &mut SessionLog) -> Vec<(u32, Vec<u8>)> {
    log.seal_tick(None)
        .map(|input| (input.player_slot.get(), input.payload.to_vec()))
        .collect()
}

/// `log`'s sealed ticks replayed through a `LogReplay`, to its last: each tick's applied inputs,
/// and the log.
fn replayed(log: SessionLog) -> Recorded {
    let mut applied = Vec::new();
    if let Some(mut replay) = LogReplay::of(&log) {
        while !replay.is_done(&log) {
            let sealed = replay.seal_tick(&log);
            applied.push(
                sealed
                    .map(|input| (input.player_slot.get(), input.payload.to_vec()))
                    .collect(),
            );
        }
    }
    Recorded { log, applied }
}

#[test]
fn inputs_apply_by_the_delay_rule_in_player_slot_order() {
    let mut log = new_log();
    let mut outcomes = Vec::new();
    let mut applied = Vec::new();
    for packets in chained() {
        for packet in packets {
            packet.submit(&mut log, &mut applied).unwrap();
            let payloads = packet.inputs.iter().map(|input| input.payload);
            outcomes.extend(payloads.zip(applied.iter().copied()));
        }
        drop(log.seal_tick(None));
    }
    // Applied at max(stamp, next tick), however long after its stamp, and a player's inputs
    // fill each tick
    // up to 2, in chain order, the rest spilling to the next. Player 0's g, h and m arrive before
    // one tick, one past the max of 2, as a network that holds packets groups them: no stamp
    // holds more than 2, so the log takes all three, and m spills.
    assert_eq!(
        outcomes,
        [
            (&b"a"[..], Tick::new(0)), // stamp 0, before tick 0
            (b"b", Tick::new(1)),      // stamp 1 is ahead of tick 0
            (b"c", Tick::new(1)),      // stamp 1, before tick 1: the second of tick 1
            (b"e", Tick::new(3)),      // stamp 0, before tick 3: at the next tick
            (b"f", Tick::new(3)),      // stamp 1, before tick 3: the second of player 1's
            (b"g", Tick::new(3)),      // stamp 2, before tick 3
            (b"h", Tick::new(3)),      // the second of player 0's tick 3
            (b"d", Tick::new(5)),      // stamp 5, before tick 3: 2 ticks ahead, the most allowed
            (b"m", Tick::new(4)),      // stamp 3, before tick 3: g and h fill it, so tick 4
            (b"n", Tick::new(4)),      // stamp 4, before tick 4: the second of tick 4
            (b"j", Tick::new(6)),      // stamp 6, before tick 4: 2 ticks ahead
        ]
    );
    assert_eq!(log.next_tick(), Tick::new(5));

    let applied = record(header(), &chained()).unwrap().applied;
    assert_eq!(applied, script_applied());
}

#[test]
fn a_replay_seals_the_same_ticks_and_leaves_the_log_as_it_was() {
    let log = published();
    let bytes = encoded(&log);
    let Recorded { mut log, applied } = replayed(log);
    assert_eq!(applied, script_applied());
    // The replay leaves the log as it was: the same file, and the inputs held for later ticks,
    // and the tail, wait to apply.
    assert_eq!(encoded(&log), bytes);
    assert_eq!(
        [seal(&mut log), seal(&mut log), seal(&mut log)].to_vec(),
        tail_applied()
    );

    // A log with no sealed tick has no replay: its next tick runs live.
    assert!(LogReplay::of(&new_log()).is_none());
}

/// A change to the sent packets, and the first packet it makes the log refuse.
#[derive(Debug)]
struct Tamper {
    name: &'static str,
    change: fn(&mut Vec<Vec<Sent<'static>>>),
    refused: LogError,
}

fn refused(tick: u64, error: InputError) -> LogError {
    LogError::Input {
        tick: Tick::new(tick),
        error,
    }
}

/// Sends with a broken chain or signature, or no player, each with the packet it makes the log
/// refuse.
fn broken_sends() -> [Tamper; 8] {
    [
        Tamper {
            name: "player 0's c dropped: the head after g and h is not the one signed",
            change: |ticks| drop(ticks[1].remove(0)),
            refused: refused(3, InputError::BadSignature),
        },
        Tamper {
            name: "player 0's g and h swapped in their packet",
            change: |ticks| ticks[3][1].inputs.swap(0, 1),
            refused: refused(3, InputError::BadSignature),
        },
        Tamper {
            name: "player 1's a altered: its signature no longer holds",
            change: |ticks| ticks[0][0].inputs[0].payload = b"z",
            refused: refused(0, InputError::BadSignature),
        },
        Tamper {
            name: "player 0's b signed over the chain head after c",
            change: |ticks| ticks[0][1].signature = ticks[1][0].signature,
            refused: refused(0, InputError::BadSignature),
        },
        Tamper {
            name: "player 1's a signed by player 0's session key",
            change: |ticks| ticks[0][0] = resent(1, &[&[(0, b"a")]], 0).remove(0),
            refused: refused(0, InputError::BadSignature),
        },
        Tamper {
            name: "player 0's b sent twice",
            change: |ticks| {
                let b = ticks[0][1].clone();
                ticks[0].push(b);
            },
            refused: refused(0, InputError::BadSignature),
        },
        Tamper {
            name: "an input from a player slot not in the header",
            change: |ticks| {
                let signature = ticks[0][0].signature;
                ticks[2].push(Sent {
                    inputs: vec![PlayerInput {
                        player_slot: PlayerSlot::new(2),
                        stamp: Tick::new(2),
                        payload: b"x",
                    }],
                    signature,
                });
            },
            refused: refused(2, InputError::UnknownPlayer),
        },
        Tamper {
            name: "a packet with no input",
            change: |ticks| {
                let signature = ticks[0][0].signature;
                ticks[2].push(Sent {
                    inputs: Vec::new(),
                    signature,
                });
            },
            refused: refused(2, InputError::EmptyPacket),
        },
    ]
}

/// Sends past a limit of the terms, each with the packet it makes the log refuse.
fn sends_past_limits() -> [Tamper; 6] {
    [
        Tamper {
            name: "player 1's a with 5 payload bytes, one over the max",
            change: |ticks| ticks[0][0] = resent(1, &[&[(0, b"abcde")]], 1).remove(0),
            refused: refused(0, InputError::PayloadTooLarge),
        },
        Tamper {
            name: "player 1 sends 3 inputs in one packet before tick 0, one over the max",
            change: |ticks| {
                ticks[0][0] = resent(1, &[&[(0, b"a"), (0, b"x"), (0, b"y")]], 1).remove(0);
            },
            refused: refused(0, InputError::TooManyInputs),
        },
        Tamper {
            name: "player 1 sends 2 inputs of stamp 0, then 1 more of stamp 0, before tick 0",
            change: |ticks| {
                let packets = resent(1, &[&[(0, b"a"), (0, b"x")], &[(0, b"y")]], 1);
                drop(ticks[0].splice(0..1, packets));
            },
            refused: refused(0, InputError::TooManyInputs),
        },
        Tamper {
            name: "player 1 stamps its second input before its first",
            change: |ticks| ticks[0][0] = resent(1, &[&[(1, b"a"), (0, b"x")]], 1).remove(0),
            refused: refused(0, InputError::StampBack),
        },
        Tamper {
            name: "player 1 sends 7 inputs before tick 0, where ticks 0 to 2 hold 6",
            change: |ticks| {
                let sends: [&[(u64, &[u8])]; 4] = [
                    &[(0, b"a"), (0, b"x")],
                    &[(1, b"x"), (1, b"x")],
                    &[(2, b"x"), (2, b"x")],
                    &[(3, b"x")],
                ];
                drop(ticks[0].splice(0..1, resent(1, &sends, 1)));
            },
            refused: refused(0, InputError::AheadOfTime),
        },
        Tamper {
            name: "player 1's packet of 2 inputs of stamp 0 and 1 of stamp 1, one over the max",
            change: |ticks| {
                let packet = resent(1, &[&[(0, b"a"), (0, b"x"), (1, b"y")]], 1).remove(0);
                ticks[0][0] = packet;
            },
            refused: refused(0, InputError::TooManyInputs),
        },
    ]
}

#[test]
fn an_input_stamped_past_the_max_lead_refuses_its_packet() {
    // Before tick 0, with a max lead of 2: a packet stamped 3 is refused, and leaves the log as
    // it was; one stamped 2 applies in tick 2.
    let mut log = new_log();
    let before = encoded(&log);
    let mut applied = Vec::new();
    let past = resent(1, &[&[(3, b"x")]], 1);
    assert_eq!(
        past[0].submit(&mut log, &mut applied),
        Err(InputError::AheadOfTime)
    );
    assert_eq!(encoded(&log), before);
    assert_eq!(log.last_stamp(PlayerSlot::new(1)), None);
    let within = resent(1, &[&[(2, b"x")]], 1);
    within[0].submit(&mut log, &mut applied).unwrap();
    assert_eq!(applied, [Tick::new(2)]);
    // A packet of two inputs, the second past the lead, is refused whole.
    let mut log = new_log();
    let mixed = resent(1, &[&[(2, b"x"), (3, b"y")]], 1);
    assert_eq!(
        mixed[0].submit(&mut log, &mut applied),
        Err(InputError::AheadOfTime)
    );
    assert_eq!(encoded(&log), before);
    // The ticks sealed, the inputs apply where they were stamped.
    let mut log = new_log();
    within[0].submit(&mut log, &mut applied).unwrap();
    assert_eq!(seal(&mut log), []);
    assert_eq!(seal(&mut log), []);
    assert_eq!(seal(&mut log), [(1, b"x".to_vec())]);
}

#[test]
fn a_late_input_past_the_max_lead_refuses_its_packet() {
    // Player 1 sends nothing for 1,000 ticks, then late inputs, two of each stamp. They spill two
    // a tick from tick 1,000, and the max lead of 2 holds ticks 1,000 to 1,002: the fourth packet,
    // whose inputs would apply in tick 1,003, is refused, however many its stamps allow.
    let mut log = new_log();
    for _ in 0..1000 {
        seal(&mut log);
    }
    let sends: [&[(u64, &[u8])]; 4] = [
        &[(0, b"a"), (0, b"b")],
        &[(1, b"c"), (1, b"d")],
        &[(2, b"e"), (2, b"f")],
        &[(3, b"g"), (3, b"h")],
    ];
    let packets = resent(1, &sends, 1);
    let mut applied = Vec::new();
    let at = |tick| [Tick::new(tick); 2];
    for (packet, tick) in packets[..3].iter().zip(1000..) {
        packet.submit(&mut log, &mut applied).unwrap();
        assert_eq!(applied, at(tick));
    }
    assert_eq!(
        packets[3].submit(&mut log, &mut applied),
        Err(InputError::AheadOfTime)
    );
    // A tick later the window holds tick 1,003.
    assert_eq!(seal(&mut log), [(1, b"a".to_vec()), (1, b"b".to_vec())]);
    packets[3].submit(&mut log, &mut applied).unwrap();
    assert_eq!(applied, at(1003));
}

#[test]
fn a_tampered_packet_is_refused() {
    for case in broken_sends().into_iter().chain(sends_past_limits()) {
        let mut ticks = chained();
        (case.change)(&mut ticks);
        // A log file with the same packets is refused for the same packet.
        let file = frame(&header(), &ticks, &[], Some(&server_seed()));
        assert_eq!(
            SessionLog::decode(&file).err(),
            Some(case.refused.clone()),
            "{}",
            case.name
        );
        assert_eq!(
            record(header(), &ticks).err(),
            Some(case.refused),
            "{}",
            case.name
        );
    }
}

#[test]
fn an_entry_past_the_files_or_the_journals_bound_is_refused() {
    // Each record of the terms takes at most their largest, 9,506 bytes, and 64 more, and the
    // session's end keeps four: 4 × 9,570 = 38,280. Player 1's packet of a, stamped 0, is its
    // player slot, its count, a's stamp, length and byte, and the 64-byte signature, 69 bytes: 70
    // in the file with its kind's byte, and 4 + 1 + 69 + 32 = 106 in the journal, framed.
    let (unit, kept) = (9_570, 4 * 9_570);
    let start = new_log().room.file_len();
    assert_eq!(start, len(encoded(&new_log()).len()));
    let bounded = |file: u64| {
        let mut log = new_log();
        assert_eq!(log.unit, unit);
        log.room.bound(start + file);
        log
    };
    let sent = resent(1, &[&[(0, b"a")], &[(0, b"b")]], 1);
    let mut applied = Vec::new();
    // A byte short of the packet and the end: refused, and the log unchanged.
    let mut log = bounded(70 + kept - 1);
    assert_eq!(
        sent[0].submit(&mut log, &mut applied),
        Err(InputError::LogFull)
    );
    assert_eq!(log.room.file_len(), start);
    // At the bound: taken. The log is full, as it refuses the next packet, and a server input.
    let mut log = bounded(70 + kept);
    sent[0].submit(&mut log, &mut applied).unwrap();
    assert_eq!(log.room.file_len(), start + 70);
    assert!(log.is_full(None));
    assert_eq!(
        sent[1].submit(&mut log, &mut applied),
        Err(InputError::LogFull)
    );
    let connected = ServerInput::Connected {
        player_slot: PlayerSlot::new(0),
    };
    assert_eq!(serve(&mut log, connected), Err(ServerInputError::LogFull));
    // Its file decodes within the same bound, and not within one a byte less.
    let file = encoded(&log);
    let within = |file_bound| Bounds {
        file: file_bound,
        journal: Bounds::MAX.journal,
    };
    assert!(SessionLog::decode_within(&file, within(start + 70 + kept)).is_ok());
    let full = LogError::Input {
        tick: Tick::new(0),
        error: InputError::LogFull,
    };
    assert_eq!(
        SessionLog::decode_within(&file, within(start + 70 + kept - 1)).err(),
        Some(full)
    );
    // A log full only once it takes a record of the most bytes and the end no more.
    let mut log = bounded(unit + kept);
    assert!(!log.is_full(None));
    sent[0].submit(&mut log, &mut applied).unwrap();
    assert!(log.is_full(None));

    // The journal counts on its own: its frames past what the log holds.
    let mut log = new_log();
    let mut journal = Journal::start(&log, MemorySink::new().boxed());
    let before = journal.file_len();
    log.journal_most = before + 106 + kept - 1;
    assert_eq!(
        sent[0].submit_to(&mut log, &mut applied, Some(&mut journal)),
        Err(InputError::LogFull)
    );
    log.journal_most += 1;
    sent[0]
        .submit_to(&mut log, &mut applied, Some(&mut journal))
        .unwrap();
    assert_eq!(journal.file_len(), before + 106);

    // Each seal takes a byte for the next tick's count of entries, and one more as the count
    // of the segment's ticks passes 127: 127 + 2 bytes in 128 seals.
    let mut log = new_log();
    for _ in 0..128 {
        drop(log.seal_tick(None));
    }
    assert_eq!(log.room.file_len(), start + 129);
    assert_eq!(len(encoded(&log).len()), start + 129);
    // A checkpoint begun keeps the room of its record: a seal and the begin, whose count of
    // segments stays a byte and whose own count of ticks takes one, leave a log of 2 bytes more
    // full within 2 + 9,570 + 5 × 9,570 bytes less one.
    let mut log = bounded(2 + 6 * unit - 1);
    drop(log.seal_tick(None));
    assert!(!log.is_full(None));
    log.begin_checkpoint(None).unwrap();
    assert_eq!(log.room.file_len(), start + 2);
    assert!(log.is_full(None));
}

#[test]
fn a_refused_packet_leaves_the_log_unchanged() {
    // The real packets still link after the refused ones, and a refused packet does not count
    // towards the max per tick.
    let sent = chained();
    let mut applied = Vec::new();
    let mut log = new_log();
    let (b, c) = (&sent[0][1], &sent[1][0]);
    let b_over_c = Sent {
        signature: c.signature,
        ..b.clone()
    };
    let three = resent(0, &[&[(1, b"b"), (1, b"x"), (1, b"y")]], 0).remove(0);
    assert_eq!(
        c.submit(&mut log, &mut applied),
        Err(InputError::BadSignature)
    );
    assert_eq!(
        b_over_c.submit(&mut log, &mut applied),
        Err(InputError::BadSignature)
    );
    assert_eq!(
        three.submit(&mut log, &mut applied),
        Err(InputError::TooManyInputs)
    );
    assert_eq!(b.submit(&mut log, &mut applied), Ok(()));
    assert_eq!(applied, [Tick::new(1)]);
    assert_eq!(c.submit(&mut log, &mut applied), Ok(()));
    assert_eq!(applied, [Tick::new(1)]);
}

#[test]
fn a_delegation_for_another_server_or_session_is_refused() {
    let cases = [
        (
            delegation_with(1, |terms| terms.server_key = x_only(42)),
            ScopeError::OtherServer,
        ),
        (
            delegation_with(1, |terms| terms.session_id = SessionId::new([32; 32])),
            ScopeError::OtherSession,
        ),
    ];
    for (delegation, error) in cases {
        let mut other = header();
        other.player_slots[1] = PlayerSlotStart::player(delegation);
        refuses(&other, error);
    }
    // A header that starts fewer player slots than the terms plan, or a player slot otherwise.
    let mut fewer = header();
    fewer.player_slots.pop();
    assert_eq!(
        SessionLog::new(fewer).err(),
        Some(HeaderError::PlayerSlotCount)
    );
    let mut bot = header();
    bot.player_slots[1] = PlayerSlotStart::Bot;
    let mismatch = HeaderError::PlanMismatch {
        player_slot: PlayerSlot::new(1),
    };
    assert_eq!(SessionLog::new(bot).err(), Some(mismatch));
    // Player 0's main key in player slot 1 too, with player slot 1's session key.
    let mut twice = header();
    let main = TestKey::signer(TestKey::of(11));
    let shared = Delegation::sign(&main, delegation(1).terms(), TestKey::NOW);
    twice.player_slots[1] = PlayerSlotStart::player(shared);
    let repeated = HeaderError::MainKeyRepeated {
        player_slot: PlayerSlot::new(1),
    };
    assert_eq!(SessionLog::new(twice.clone()).err(), Some(repeated.clone()));
    assert_eq!(
        SessionLog::decode(&frame(&twice, &[], &[], None)).err(),
        Some(LogError::Header(repeated))
    );

    // The largest record of the terms, a checkpoint's: each of the 2 player slots carries a
    // delegation of at most 4,096 bytes and its length, 4,101, and its inputs still to apply, 2 a
    // stamp over the lead and the next tick, 3 stamps, each a tick, a player slot, a stamp, a
    // length and 4 bytes, 10 + 5 + 10 + 5 + 4 = 34: 4,101 + 204 + 256 = 4,561 a player slot; then
    // two hashes, the signature and the slack, 64 + 64 + 256 = 384: 2 × 4,561 + 384 = 9,506. A
    // packet takes 2 × 19 + 320 = 358, a server input 4,101 + 320 = 4,421, the header 2 × 4,357
    // + 2 × 32 + 5 + 256 = 9,039.
    assert_eq!(terms().largest_record(), Some(9_506));
    // A lead of 2¹⁸ ticks lets each player slot hold 2 × (2¹⁸ + 1) inputs of 34 bytes, past 16 MiB
    // in all.
    let mut far = header();
    far.terms.inputs.max_lead = Ticks::new(1 << 18);
    assert_eq!(
        SessionLog::new(far).err(),
        Some(HeaderError::RecordTooLarge)
    );
    let mut endless = header();
    endless.terms.inputs.max_lead = Ticks::new(u64::MAX);
    assert_eq!(endless.terms.largest_record(), None);
    assert_eq!(
        SessionLog::new(endless).err(),
        Some(HeaderError::RecordTooLarge)
    );

    // The session id hashes the terms, so a change to any of them leaves every delegation
    // naming another session.
    let changes: [fn(&mut SessionTerms); 20] = [
        |terms| terms.server_key = x_only(42),
        |terms| terms.tick_hz = NonZeroU32::new(301).unwrap(),
        |terms| terms.inputs.max_lead = Ticks::new(terms.inputs.max_lead.get() + 1),
        |terms| terms.inputs.max_payload_len += 1,
        |terms| terms.inputs.max_per_tick += 1,
        |terms| terms.seed_commitment = SeedChain::new([6; 32], SegmentCount::MIN).commitment(),
        |terms| terms.release = Version::new(0, 1, 1),
        |terms| terms.mode = PackageFingerprint::new([50; 32]),
        |terms| terms.map = MapName::parse("lanes").unwrap(),
        |terms| terms.dependencies[1] = PackageFingerprint::new([54; 32]),
        |terms| terms.dependencies.swap(0, 1),
        |terms| terms.player_slots[1] = PlayerSlotPlan::Bot,
        |terms| terms.visibility[1] = 1,
        |terms| terms.visibility.push(0),
        |terms| terms.options[1] = 1,
        |terms| terms.options.push(0),
        |terms| terms.player_slot_picks[1] = 0,
        |terms| terms.player_slot_picks.push(255),
        |terms| terms.teams[0] = 0,
        |terms| terms.teams.push(255),
    ];
    for (at, change) in changes.into_iter().enumerate() {
        let mut other = header();
        change(&mut other.terms);
        let error = if other.terms.server_key == server_key() {
            ScopeError::OtherSession
        } else {
            ScopeError::OtherServer
        };
        let refused = HeaderError::Scope {
            player_slot: PlayerSlot::new(0),
            error,
        };
        assert_eq!(SessionLog::new(other).err(), Some(refused), "change {at}");
    }

    // The id, as the protocol spells it (05-protocol-spec.md, Keys).
    let mut spelled = Hasher::new_derive_key("campfire/session-id/v7");
    spelled
        .update(&server_key().to_byte_array())
        .update(&300_u32.to_le_bytes())
        .update(&2_u64.to_le_bytes())
        .update(&4_u32.to_le_bytes())
        .update(&2_u32.to_le_bytes())
        .update(SEED_CHAIN.commitment().as_bytes())
        .update(&5_u64.to_le_bytes())
        .update(b"0.1.0")
        .update(&[51; 32])
        // The map's name, after its length.
        .update(&4_u64.to_le_bytes())
        .update(b"lane")
        .update(&2_u64.to_le_bytes())
        .update(&[52; 32])
        .update(&[53; 32])
        // 2 player slots, each a player's.
        .update(&2_u64.to_le_bytes())
        .update(&[0, 0])
        // The visibility's 3 bytes, after their length.
        .update(&3_u64.to_le_bytes())
        .update(&VISIBILITY)
        // 2 options' picks, after their count, then 2 player slot picks, player slot 1's none,
        // then 2 player slots' teams, player slot 0's none.
        .update(&2_u64.to_le_bytes())
        .update(&[2, 0])
        .update(&2_u64.to_le_bytes())
        .update(&[1, 255])
        .update(&2_u64.to_le_bytes())
        .update(&[255, 0]);
    assert_eq!(session_id().as_bytes(), spelled.finalize().as_bytes());
}

/// `other` fails to start a log, and to decode, as player 1's delegation fails with `error`.
fn refuses(other: &SessionHeader, error: ScopeError) {
    let refused = HeaderError::Scope {
        player_slot: PlayerSlot::new(1),
        error,
    };
    assert_eq!(SessionLog::new(other.clone()).err(), Some(refused.clone()));
    assert_eq!(
        SessionLog::decode(&frame(other, &[], &[], None)).err(),
        Some(LogError::Header(refused))
    );
}

#[test]
fn each_segment_seed_comes_from_its_chain_seed_and_the_signed_contributions() {
    let digest = |parts: &[&[u8]]| {
        let mut hasher = Hasher::new_derive_key("campfire/segment-seed/v1");
        for part in parts {
            hasher.update(part);
        }
        *hasher.finalize().as_bytes()
    };
    let (s0, s1) = (SEED_CHAIN.seed(0), SEED_CHAIN.seed(1));

    let expected = [0, 1].map(|segment: u32| {
        SegmentSeed::new(digest(&[
            &segment.to_le_bytes(),
            SEED_CHAIN.seed(segment).as_bytes(),
            &[6; 32],
            &[7; 32],
        ]))
    });
    assert_ne!(expected[0], expected[1]);
    for (segment, expected) in (0..).zip(&expected) {
        let seed = header().segment_seed(segment, &SEED_CHAIN.seed(segment));
        assert_eq!(&seed, expected);
    }
    // A seed of another segment, or of no chain of the commitment's, is no seed of its chain.
    let commitment = header().terms.seed_commitment;
    assert!(ServerSeeds::new(1, s1.clone()).commits_to(&commitment));
    for (segment, server_seed) in [(0, &s1), (1, &s0), (0, &ServerSeed::new([4; 32]))] {
        let seeds = ServerSeeds::new(segment, server_seed.clone());
        assert!(!seeds.commits_to(&commitment), "{segment}: {server_seed:?}");
    }

    // Each signed contribution counts in every segment, and so does their player slot order.
    let mut changed = header();
    changed.player_slots[1] = PlayerSlotStart::player(delegation_with(1, |terms| {
        let mut contribution = *terms.seed_contribution.as_bytes();
        contribution[31] ^= 1;
        terms.seed_contribution = SeedContribution::new(contribution);
    }));
    let mut swapped = header();
    swapped.player_slots.swap(0, 1);
    for other in [changed, swapped] {
        for (segment, expected) in (0..).zip(&expected) {
            let seed = other.segment_seed(segment, &SEED_CHAIN.seed(segment));
            assert_ne!(&seed, expected, "{segment}: {other:?}");
        }
    }

    let mut log = new_log();
    assert_eq!(log.revealed_seed(), None);
    log.reveal_seed(s0.clone());
    assert_eq!(log.revealed_seed(), Some(&s0));
}

#[test]
#[should_panic(expected = "the server reveals the seed it committed to")]
fn revealing_another_seed_is_a_bug() {
    SessionLog::new(header())
        .unwrap()
        .reveal_seed(SEED_CHAIN.seed(1));
}

/// A log file written piece by piece, apart from `SessionLog::encode`, from any header: `ticks`
/// sealed, then `tail`.
fn frame(
    header: &SessionHeader,
    ticks: &[Vec<Sent<'_>>],
    tail: &[Sent<'_>],
    revealed: Option<&ServerSeed>,
) -> Vec<u8> {
    let mut bytes = b"campfire/session-log/v15".to_vec();
    let terms = &header.terms;
    put(&mut bytes, &terms.server_key.to_byte_array());
    put(&mut bytes, &terms.tick_hz);
    put(&mut bytes, &terms.inputs.max_lead);
    put(&mut bytes, &terms.inputs.max_payload_len);
    put(&mut bytes, &terms.inputs.max_per_tick);
    put(&mut bytes, &terms.seed_commitment);
    put(&mut bytes, &terms.release.to_string());
    put(&mut bytes, &terms.mode);
    put(&mut bytes, &terms.map);
    put(&mut bytes, &terms.dependencies);
    put(&mut bytes, &terms.player_slots);
    put(&mut bytes, &terms.visibility);
    put(&mut bytes, &terms.options);
    put(&mut bytes, &terms.player_slot_picks);
    put(&mut bytes, &terms.teams);
    put(
        &mut bytes,
        &u32::try_from(header.player_slots.len()).unwrap(),
    );
    for start in &header.player_slots {
        put(&mut bytes, &start.plan().code());
        if let PlayerSlotStart::Player(delegation) = start {
            put(&mut bytes, delegation.json());
        }
    }
    // The first segment, 0, and one segment.
    put(&mut bytes, &0_u32);
    put(&mut bytes, &1_u32);
    put(&mut bytes, &u64::try_from(ticks.len()).unwrap());
    for packets in ticks.iter().map(Vec::as_slice).chain([tail]) {
        put(&mut bytes, &u32::try_from(packets.len()).unwrap());
        for packet in packets {
            put(&mut bytes, &PACKET_ENTRY);
            put(&mut bytes, &packet.player_slot().get());
            put(&mut bytes, &u32::try_from(packet.inputs.len()).unwrap());
            for input in &packet.inputs {
                put(&mut bytes, &input.stamp);
                put(&mut bytes, input.payload);
            }
            put(&mut bytes, &packet.signature);
        }
    }
    put(&mut bytes, &revealed);
    put(&mut bytes, &None::<()>);
    bytes
}

/// The script recorded and sealed, the tail recorded after the last tick, and the seed revealed.
fn published() -> SessionLog {
    let mut sent = chained_with_tail();
    let tail = sent.pop().unwrap();
    let mut log = record(header(), &sent).unwrap().log;
    let mut applied = Vec::new();
    for packet in tail {
        packet.submit(&mut log, &mut applied).unwrap();
    }
    log.reveal_seed(server_seed());
    log
}

fn encoded(log: &SessionLog) -> Vec<u8> {
    let mut bytes = vec![0xAA; 3];
    log.encode(&mut bytes);
    bytes
}

#[test]
fn a_log_file_decodes_to_the_same_log() {
    let mut log = published();
    let bytes = encoded(&log);
    let mut sent = chained_with_tail();
    let tail = sent.pop().unwrap();
    assert_eq!(bytes, frame(&header(), &sent, &tail, Some(&server_seed())));

    let mut decoded = SessionLog::decode(&bytes).unwrap();
    assert_eq!(decoded.header(), log.header());
    assert_eq!(decoded.revealed_seed(), Some(&server_seed()));
    assert_eq!(decoded.next_tick(), Tick::new(5));
    assert_eq!(encoded(&decoded), bytes);
    let live = record(header(), &sent).unwrap().applied;
    let decoded_again = SessionLog::decode(&bytes).unwrap();
    assert_eq!(replayed(decoded_again).applied, live);

    // What waits, waits in both logs: d applies at tick 5, k and j at 6, l at 7.
    let expected = tail_applied();
    let three = |log: &mut SessionLog| [seal(log), seal(log), seal(log)].to_vec();
    assert_eq!(three(&mut log), expected);
    assert_eq!(three(&mut decoded), expected);

    // An unpublished log, and one with no ticks, decode too.
    let empty = new_log();
    for log in [record(header(), &sent).unwrap().log, empty] {
        let bytes = encoded(&log);
        let decoded = SessionLog::decode(&bytes).unwrap();
        assert_eq!(decoded.revealed_seed(), None);
        assert_eq!(decoded.next_tick(), log.next_tick());
        assert_eq!(encoded(&decoded), bytes);
    }
}

/// Postcard's varint of `len`, for a length below 2¹⁴: the low 7 bits with the high bit set,
/// then the rest.
fn varint(len: usize) -> Vec<u8> {
    assert!((128..1 << 14).contains(&len), "{len} takes 2 bytes");
    vec![
        u8::try_from(len & 0x7F).unwrap() | 0x80,
        u8::try_from(len >> 7).unwrap(),
    ]
}

#[test]
fn a_log_file_has_its_layout() {
    let mut log = new_log();
    let a = chained()[0][0].clone();
    let mut applied = Vec::new();
    a.submit(&mut log, &mut applied).unwrap();
    let disconnected = ServerInput::Disconnected {
        player_slot: PlayerSlot::new(0),
    };
    let place = log.next_place();
    let signature = TestKey::signer(TestKey::server()).sign(&PlacedInput {
        input: &disconnected,
        session_id: session_id(),
        place,
    });
    serve(&mut log, disconnected).unwrap();
    drop(log.seal_tick(None));
    log.reveal_seed(server_seed());

    let [first, second] = [0, 1].map(delegation);
    let expected = [
        &b"campfire/session-log/v15"[..],
        // The terms, and no session id: it is their hash.
        &server_key().to_byte_array(),
        // 300 ticks a second = 0b10_0101100: varint 0xAC 0x02. Max input lead 2, payload length
        // 4, inputs per tick 2.
        &[0xAC, 0x02, 2, 4, 2],
        SEED_CHAIN.commitment().as_bytes(),
        // The release as a length and UTF-8, the mode's fingerprint, the map's name as a length
        // and UTF-8, and the count and fingerprints of its 2 dependencies.
        &[5],
        b"0.1.0",
        &[51; 32],
        &[4],
        b"lane",
        &[2],
        &[52; 32],
        &[53; 32],
        // The plan of 2 player slots, each a player's.
        &[2, 0, 0],
        // The visibility's 3 bytes, after their length, the 2 options' picks, the 2 player slot
        // picks, player slot 1's none, then the 2 player slots' teams, player slot 0's none.
        &[3, 7, 0, 1],
        &[2, 2, 0],
        &[2, 1, 255],
        &[2, 255, 0],
        // 2 player slots, each a player's start, 0, and the delegation's JSON as a length and
        // UTF-8.
        &[2, 0],
        &varint(first.json().len()),
        first.json().as_bytes(),
        &[0],
        &varint(second.json().len()),
        second.json().as_bytes(),
        // From segment 0, 1 segment of 1 tick with 2 entries. A packet, 0: player slot 1, 1 input:
        // stamp 0, 1 payload byte.
        &[0, 1, 1, 2, 0, 1, 1, 0, 1],
        b"a",
        &a.signature.to_bytes(),
        // A server input, 1: `Disconnected`, the sixth kind, 5, of player slot 0.
        &[1, 5, 0],
        &signature.to_bytes(),
        // No entry since the tick, then the revealed seed, and no result.
        &[0, 1],
        server_seed().as_bytes(),
        &[0],
    ]
    .concat();
    assert_eq!(encoded(&log), expected);

    // A rate of 0 ticks a second does not decode.
    let tick_at = b"campfire/session-log/v15".len() + 32;
    let zero_rate = [&expected[..tick_at], &[0], &expected[tick_at + 2..]].concat();
    assert!(matches!(
        SessionLog::decode(&zero_rate),
        Err(LogError::Malformed(_))
    ));
}

/// The smallest log with every kind of byte a log file holds: the header of 2 players; 1 tick
/// with 1 packet of 2 inputs and a server input; a checkpoint, whose carry holds both players
/// and an input still due; 1 packet after it; the revealed seed; and the result.
fn minimal() -> SessionLog {
    let mut log = new_log();
    play_minimal(&mut log, None);
    log.reveal_seed(SEED_CHAIN.seed(1));
    log
}

/// Records into `log`, of `header()` and new, what `minimal` holds before its reveal, each record
/// into `journal` too, when one is given.
fn play_minimal(log: &mut SessionLog, journal: Option<&mut Journal>) {
    let mut journal = journal;
    let mut applied = Vec::new();
    let sent = resent(1, &[&[(0, b"a"), (1, b"b")], &[(1, b"c")]], 1);
    sent[0]
        .submit_to(log, &mut applied, journal.as_deref_mut())
        .unwrap();
    let connected = ServerInput::Connected {
        player_slot: PlayerSlot::new(0),
    };
    serve_to(log, connected, journal.as_deref_mut()).unwrap();
    drop(log.seal_tick(journal.as_deref_mut()));
    log.begin_checkpoint(journal.as_deref_mut()).unwrap();
    let record = Checkpoint {
        segment: 1,
        tick: log.next_tick(),
        state_hash: StateHash::new([3; 32]),
        snapshot: SnapshotFingerprint::new([4; 32]),
        carry: log.carry(),
    };
    let signature = TestKey::signer(TestKey::server()).sign(&InSession {
        session_id: session_id(),
        record: &record,
    });
    log.record_save(record, &signature, journal.as_deref_mut())
        .unwrap();
    sent[1]
        .submit_to(log, &mut applied, journal.as_deref_mut())
        .unwrap();
    let result = SessionResult {
        tick: log.next_tick(),
        outcome: Outcome::Won { team: 1 },
        state_hash: StateHash::new([5; 32]),
    };
    let signature = TestKey::signer(TestKey::server()).sign(&InSession {
        session_id: session_id(),
        record: &result,
    });
    log.record_result(result, &signature, journal).unwrap();
}

#[test]
fn every_truncation_and_every_flip_of_a_log_file_is_refused() {
    // A signature, a chain link or the commitment covers every byte: the session id hashes the
    // terms, each main key signs its delegation with the contribution, each session key its
    // inputs, the server key the checkpoint a file starts at, and the reveal checks against the
    // commitment. So in the whole file, and in the one from the checkpoint on.
    let log = minimal();
    let mut based = Vec::new();
    log.encode_from(1, &mut based);
    for bytes in [encoded(&log), based] {
        assert_truncations_and_flips_refused(&bytes);
    }
}

/// Asserts that every truncation of `bytes`, the file of `minimal` or a part of it, and every
/// flip of 0x01 or 0x80 of one of its bytes, is refused.
fn assert_truncations_and_flips_refused(bytes: &[u8]) {
    assert_eq!(
        SessionLog::decode(bytes).map(|log| log.next_tick()),
        Ok(Tick::new(1))
    );
    let tag = b"campfire/session-log/v15".len();
    // Each byte on a core of its own, as the sweep is long (02-engine-core.md, A sweep runs on
    // every core).
    Parallel::map_init(bytes.len(), Vec::new, |corrupt, at| {
        let expected = if at < tag {
            LogError::NotLog
        } else {
            LogError::Truncated
        };
        assert_eq!(
            SessionLog::decode(&bytes[..at]).err(),
            Some(expected),
            "truncated to {at} bytes"
        );
        // 0x01 keeps most bytes well-formed and reaches the checks of what they mean, and 0x80
        // breaks their encoding; 0xFF reaches nothing the two do not, but a variant past the
        // last, which `flawed_server_entries_are_refused` writes.
        for flip in [0x01, 0x80] {
            corrupt.clear();
            corrupt.extend_from_slice(bytes);
            corrupt[at] ^= flip;
            assert!(
                SessionLog::decode(corrupt).is_err(),
                "byte {at} ^ {flip:#x}"
            );
        }
    });
}

#[test]
fn flawed_server_entries_are_refused() {
    // `mixed_log` with one server input before its first tick, which ends its file: the entry
    // count 1, the kind 1, `Disconnected`'s 5 and player slot 0, the signature, no reveal and no
    // result.
    let mut log = mixed_log();
    let disconnected = ServerInput::Disconnected {
        player_slot: PlayerSlot::new(0),
    };
    serve(&mut log, disconnected).unwrap();
    let valid = encoded(&log);
    let kind_at = valid.len() - 2 - 64 - 2 - 1;
    assert_eq!(valid[kind_at - 1..kind_at + 3], [1, 1, 5, 0]);
    let with = |at: usize, byte: u8| {
        let mut bytes = valid.clone();
        bytes[at] = byte;
        SessionLog::decode(&bytes).err()
    };
    let tick = Tick::new(0);
    assert_eq!(with(kind_at, 2), Some(LogError::UnknownEntry));
    // A variant past the last, which no flip of
    // `every_truncation_and_every_flip_of_a_log_file_is_refused` writes.
    assert_eq!(
        with(kind_at + 1, 200),
        Some(LogError::ServerDecode {
            tick,
            // A variant past an enum's last, as postcard refuses it.
            error: ServerInputDecodeError::Malformed(
                Binary::decode::<Outcome>(&[100]).unwrap_err()
            ),
        })
    );
    // `Connected` in place of `Disconnected`: the signature no longer holds.
    let bad_signature = LogError::Server {
        tick,
        error: ServerInputError::BadSignature,
    };
    assert_eq!(with(kind_at + 1, 4), Some(bad_signature));
}

#[test]
fn flawed_log_files_are_refused() {
    let sent = chained();
    let valid = frame(&header(), &sent, &[], None);
    assert!(SessionLog::decode(&valid).is_ok());

    // The ticks count 5, after the tag, the header and the segment count, as the overlong varint
    // 0x85 0x00: the file of a log with no tick ends with the count 0, no packet, no reveal and
    // no result.
    let count_at = encoded(&new_log()).len() - 4;
    assert_eq!(valid[count_at], 5);
    let overlong = [&valid[..count_at], &[0x85, 0x00], &valid[count_at + 1..]].concat();

    // Player 1's delegation signature, its first hex digit moved to its next digit.
    let json = delegation(1).json().to_owned();
    let json_at = valid
        .windows(json.len())
        .position(|window| window == json.as_bytes())
        .unwrap();
    let sig_at = json_at + json.find("\"sig\":\"").unwrap() + "\"sig\":\"".len();
    let mut forged = valid.clone();
    forged[sig_at] = if forged[sig_at] == b'0' { b'1' } else { b'0' };
    // Player 1's start, before the two bytes of its JSON's length, as no kind of start.
    let mut unknown_start = valid.clone();
    assert_eq!(unknown_start[json_at - 3], 0);
    unknown_start[json_at - 3] = 3;

    let cases = [
        (b"not a log".to_vec(), LogError::NotLog),
        (valid[..valid.len() - 1].to_vec(), LogError::Truncated),
        ([valid.as_slice(), &[0]].concat(), LogError::Trailing),
        (
            [&valid[..valid.len() - 1], &[2]].concat(),
            // An option's tag past 1, as postcard refuses it.
            LogError::Malformed(match Binary::decode::<Option<u8>>(&[2]) {
                Err(BinaryError::Malformed(malformed)) => malformed,
                other => panic!("an option's tag of 2 is malformed: {other:?}"),
            }),
        ),
        (
            frame(&header(), &sent, &[], Some(&ServerSeed::new([4; 32]))),
            LogError::WrongSeed,
        ),
        // Segment 1's seed is in the chain, but not the seed of the one segment the log holds.
        (
            frame(&header(), &sent, &[], Some(&SEED_CHAIN.seed(1))),
            LogError::WrongSeed,
        ),
        (overlong, LogError::NotCanonical),
        (
            forged,
            LogError::Header(HeaderError::Delegation {
                player_slot: PlayerSlot::new(1),
                error: DelegationError::BadSignature,
            }),
        ),
        (
            unknown_start,
            LogError::Header(HeaderError::UnknownStart {
                player_slot: PlayerSlot::new(1),
            }),
        ),
    ];
    for (at, (bytes, error)) in cases.into_iter().enumerate() {
        assert_eq!(SessionLog::decode(&bytes).err(), Some(error), "case {at}");
    }
}

/// The terms of three player slots: a player's, a bot's and an open one.
fn mixed_terms() -> SessionTerms {
    SessionTerms {
        player_slots: vec![
            PlayerSlotPlan::Player,
            PlayerSlotPlan::Bot,
            PlayerSlotPlan::Open,
        ],
        ..terms()
    }
}

/// The delegation, in the session of `mixed_terms`, of the main key of player `main` for the
/// session key of player `key`.
fn mixed_delegation(main: u32, key: u32) -> Delegation {
    let terms = DelegationTerms {
        session_key: session_key(key).x_only_public_key().0,
        server_key: server_key(),
        session_id: mixed_terms().session_id(),
        seed_contribution: SeedContribution::new([6; 32]),
        expiration: TestKey::NOW + 86_400,
        name: None,
    };
    let main_key = TestKey::of(u8::try_from(11 + main).unwrap());
    TestKey::delegation(main_key, &terms)
}

/// A log of `mixed_terms`: player 0 in player slot 0, a bot in player slot 1, player slot 2 open.
fn mixed_log() -> SessionLog {
    SessionLog::new(SessionHeader {
        terms: mixed_terms(),
        player_slots: vec![
            PlayerSlotStart::player(mixed_delegation(0, 0)),
            PlayerSlotStart::Bot,
            PlayerSlotStart::Open,
        ],
    })
    .unwrap()
}

/// `input` served into `log`, which signs it with the server key at its next place. A log file
/// with it decodes, recording each server input with its signature, which `record_server` checks.
fn serve(log: &mut SessionLog, input: ServerInput<'_>) -> Result<(), ServerInputError> {
    serve_to(log, input, None)
}

/// `input` served into `log` as `serve` does, its record into `journal`.
fn serve_to(
    log: &mut SessionLog,
    input: ServerInput<'_>,
    journal: Option<&mut Journal>,
) -> Result<(), ServerInputError> {
    log.serve(input, &TestKey::signer(TestKey::server()), journal)
}

/// A packet of `inputs`, `(stamp, payload)` each, that the session key of `key` signs on the chain
/// `chain` of `player_slot`, in the session of `mixed_terms`.
fn mixed_packet(
    chain: &mut InputChain,
    inputs: &[(u64, &'static [u8])],
    key: u32,
) -> Sent<'static> {
    let inputs = inputs
        .iter()
        .map(|&(stamp, payload)| chain.extend(Tick::new(stamp), payload))
        .collect();
    let signature =
        TestKey::signer(session_key(key)).sign(&chain.signed_head(mixed_terms().session_id()));
    Sent { inputs, signature }
}

/// Player `main`'s join of `player_slot` with the session key of `key`, in the session of
/// `mixed_terms`.
fn joins(player_slot: u32, main: u32, key: u32) -> ServerInput<'static> {
    ServerInput::Join {
        player_slot: PlayerSlot::new(player_slot),
        delegation: mixed_delegation(main, key),
    }
}

/// The leave of `player_slot`'s player after the grace period, the player slot becoming `becomes`.
fn leaves(player_slot: u32, becomes: AfterLeave) -> ServerInput<'static> {
    ServerInput::Leave {
        player_slot: PlayerSlot::new(player_slot),
        reason: LeaveReason::Grace,
        becomes,
    }
}

fn bot(player_slot: u32, payload: &[u8]) -> ServerInput<'_> {
    ServerInput::Bot {
        player_slot: PlayerSlot::new(player_slot),
        payload,
    }
}

/// Server inputs a log of `mixed_log` refuses before tick 1 for their structure alone: a bot's
/// commands for a player's player slot, a join of a player's player slot, a join of the open one by
/// the main key of player slot 0's player, a leave of the bot's, a renewal by another main key, a
/// join of a delegation of another session, and an input for no player slot.
fn refused_by_structure() -> [(ServerInput<'static>, ServerInputError); 7] {
    let renewal = ServerInput::Renew {
        player_slot: PlayerSlot::new(0),
        delegation: mixed_delegation(1, 1),
    };
    let other_session = ServerInput::Join {
        player_slot: PlayerSlot::new(2),
        delegation: delegation(1),
    };
    [
        (bot(0, b""), ServerInputError::NotBot),
        (joins(0, 1, 1), ServerInputError::Occupied),
        (joins(2, 0, 2), ServerInputError::MainKeyHeld),
        (leaves(1, AfterLeave::Bot), ServerInputError::NotPlayer),
        (renewal, ServerInputError::OtherPlayer),
        (
            other_session,
            ServerInputError::Scope(ScopeError::OtherSession),
        ),
        (bot(7, b""), ServerInputError::UnknownPlayerSlot),
    ]
}

#[test]
fn a_bots_commands_apply_in_player_slot_order_and_the_log_refuses_inputs_its_structure_forbids() {
    let player_slot = PlayerSlot::new;
    let mut log = mixed_log();
    let mut applied = Vec::new();
    let mut zero = InputChain::new(player_slot(0), mixed_delegation(0, 0).chain_root());
    // Before tick 0: player 0's packet, stamped 0 and 1; the bot's commands, which apply in tick 0
    // after player slot 0's, by player slot; player 0's link fails. A packet for the bot's player
    // slot, or for the open one, is refused: no player controls it.
    mixed_packet(&mut zero, &[(0, b"p"), (1, b"q")], 0)
        .submit(&mut log, &mut applied)
        .unwrap();
    serve(&mut log, bot(1, b"x")).unwrap();
    serve(
        &mut log,
        ServerInput::Disconnected {
            player_slot: player_slot(0),
        },
    )
    .unwrap();
    for other in [1, 2] {
        let mut chain = InputChain::new(player_slot(other), mixed_delegation(0, 0).chain_root());
        let refused = mixed_packet(&mut chain, &[(0, b"r")], 0).submit(&mut log, &mut applied);
        assert_eq!(refused, Err(InputError::NotPlayer), "player slot {other}");
    }
    assert_eq!(seal(&mut log), [(0, b"p".to_vec()), (1, b"x".to_vec())]);

    // Each change the structure refuses; then the bot's two commands fill tick 1, four more
    // spill, two to tick 2 and two to tick 3, as far as the max lead of 2 past tick 1 reaches,
    // and a seventh is refused.
    for (input, error) in refused_by_structure() {
        assert_eq!(serve(&mut log, input.clone()), Err(error), "{input:?}");
    }
    for payload in [b"y", b"z", b"1", b"2", b"3", b"4"] {
        serve(&mut log, bot(1, payload)).unwrap();
    }
    assert_eq!(
        serve(&mut log, bot(1, b"5")),
        Err(ServerInputError::AheadOfTime)
    );
    // A signature at another place is refused: the next server input of tick 1 is the third.
    let input = ServerInput::Connected {
        player_slot: player_slot(0),
    };
    let early = InputPlace {
        tick: log.next_tick(),
        index: 0,
    };
    let stale = TestKey::signer(TestKey::server()).sign(&PlacedInput {
        input: &input,
        session_id: log.session_id(),
        place: early,
    });
    assert_eq!(
        log.record_server(input, &stale, None),
        Err(ServerInputError::BadSignature)
    );
    // Player 0 renews their session key: the chain goes on, now signed by key 3, and their q,
    // held for tick 1, still applies there, before the bot's.
    let renewal = ServerInput::Renew {
        player_slot: player_slot(0),
        delegation: mixed_delegation(0, 3),
    };
    serve(&mut log, renewal).unwrap();
    mixed_packet(&mut zero, &[(2, b"s")], 3)
        .submit(&mut log, &mut applied)
        .unwrap();
    assert_eq!(
        seal(&mut log),
        [(0, b"q".to_vec()), (1, b"y".to_vec()), (1, b"z".to_vec())]
    );
    // The spilled commands apply in ticks 2 and 3, after player 0's s in player slot order.
    assert_eq!(
        seal(&mut log),
        [(0, b"s".to_vec()), (1, b"1".to_vec()), (1, b"2".to_vec())]
    );
    assert_eq!(seal(&mut log), [(1, b"3".to_vec()), (1, b"4".to_vec())]);
}

/// `mixed_log` through ticks 0 and 1 of the test before: player 0's p and q, the bot's x, y and
/// z, and player 0's renewal to key 3 and their s; with player 0's chain.
fn two_ticks_played() -> (SessionLog, InputChain) {
    let player_slot = PlayerSlot::new;
    let mut log = mixed_log();
    let mut applied = Vec::new();
    let mut zero = InputChain::new(player_slot(0), mixed_delegation(0, 0).chain_root());
    mixed_packet(&mut zero, &[(0, b"p"), (1, b"q")], 0)
        .submit(&mut log, &mut applied)
        .unwrap();
    serve(&mut log, bot(1, b"x")).unwrap();
    serve(
        &mut log,
        ServerInput::Disconnected {
            player_slot: player_slot(0),
        },
    )
    .unwrap();
    drop(log.seal_tick(None));
    for payload in [b"y", b"z"] {
        serve(&mut log, bot(1, payload)).unwrap();
    }
    let renewal = ServerInput::Renew {
        player_slot: player_slot(0),
        delegation: mixed_delegation(0, 3),
    };
    serve(&mut log, renewal).unwrap();
    mixed_packet(&mut zero, &[(2, b"s")], 3)
        .submit(&mut log, &mut applied)
        .unwrap();
    drop(log.seal_tick(None));
    (log, zero)
}

#[test]
fn a_leave_and_a_join_change_who_controls_a_player_slot_and_the_log_replays_them() {
    let player_slot = PlayerSlot::new;
    let (mut log, zero) = two_ticks_played();
    let mut applied = Vec::new();
    // Player 0 leaves, and its player slot goes to a bot: their s, held for tick 2, never applies,
    // and their packets are refused from then on. Player 1 joins the open player slot 2.
    serve(&mut log, leaves(0, AfterLeave::Bot)).unwrap();
    let refused = mixed_packet(&mut zero.clone(), &[(2, b"t")], 3).submit(&mut log, &mut applied);
    assert_eq!(refused, Err(InputError::NotPlayer));
    serve(&mut log, joins(2, 1, 1)).unwrap();
    assert_eq!(seal(&mut log), Vec::<(u32, Vec<u8>)>::new());
    let at = |tick: u64, at: u32, kind| PlayerSlotChange {
        tick: Tick::new(tick),
        player_slot: player_slot(at),
        kind,
    };
    let left = at(
        2,
        0,
        PlayerSlotChangeKind::Left {
            becomes: AfterLeave::Bot,
        },
    );
    let joined_open = at(2, 2, PlayerSlotChangeKind::Joined { from: Taken::Open });
    assert_eq!(log.sealed_changes(), [left, joined_open]);
    // The log's own view: player slot 0 a bot's, left by player 0's main key; player slot 1 the
    // bot's; player slot 2 player 1's, on the chain their join starts, from the root of its place,
    // the second server input before tick 2; and the server inputs as logged.
    let main = |player: u32| *mixed_delegation(player, player).main_key();
    assert_eq!(log.controller(player_slot(0)), Some(Controller::Bot));
    assert_eq!(log.leaver(player_slot(0)), Some(main(0)));
    let delegation = mixed_delegation(1, 1);
    assert_eq!(*delegation.main_key(), main(1));
    assert_eq!(
        delegation.terms().session_key,
        session_key(1).x_only_public_key().0
    );
    let joiner = Controller::Player {
        delegation: &delegation,
        chain: InputChain::joined(
            player_slot(2),
            mixed_delegation(1, 1).id(),
            InputPlace {
                tick: Tick::new(2),
                index: 1,
            },
        ),
    };
    assert_eq!(log.controller(player_slot(2)), Some(joiner));
    assert_eq!(log.controller(player_slot(3)), None);
    assert_eq!(
        log.played_player_slots().collect::<Vec<_>>(),
        [player_slot(2)]
    );
    assert_eq!(log.player_slot_count(), 3);
    // The bot's x and player 0's link down before tick 0; the bot's y and z, and player 0's
    // renewal, before tick 1; the leave and the join before tick 2.
    assert_eq!(log.server_inputs().count(), 7);
    assert!(matches!(
        log.server_inputs().last(),
        Some(ServerInput::Join { player_slot: taken, .. }) if taken == player_slot(2)
    ));
    // Player 0 takes their own player slot back from the bot; a third player may not take player
    // 1's. Player 1 leaves player slot 2, reserved for them: another player may not take it either.
    serve(&mut log, joins(0, 0, 0)).unwrap();
    assert_eq!(
        serve(&mut log, joins(2, 2, 2)),
        Err(ServerInputError::Occupied)
    );
    serve(&mut log, leaves(2, AfterLeave::Reserve)).unwrap();
    assert_eq!(
        serve(&mut log, joins(2, 2, 2)),
        Err(ServerInputError::Reserved)
    );
    // Player 0, back with the delegation they started with, on the new chain of their join, the
    // first server input before tick 3, sends again. Their first packet, signed on the chain
    // from that delegation's id, which they joined with before, is refused: the host may not log
    // it again.
    let first = mixed_packet(
        &mut InputChain::new(player_slot(0), mixed_delegation(0, 0).chain_root()),
        &[(0, b"p"), (1, b"q")],
        0,
    );
    assert_eq!(
        first.submit(&mut log, &mut applied),
        Err(InputError::BadSignature)
    );
    let place = InputPlace {
        tick: Tick::new(3),
        index: 0,
    };
    let mut back = InputChain::joined(player_slot(0), mixed_delegation(0, 0).id(), place);
    mixed_packet(&mut back, &[(3, b"u")], 0)
        .submit(&mut log, &mut applied)
        .unwrap();
    assert_eq!(seal(&mut log), [(0, b"u".to_vec())]);
    let own = at(3, 0, PlayerSlotChangeKind::Joined { from: Taken::Own });
    let reserved = at(
        3,
        2,
        PlayerSlotChangeKind::Left {
            becomes: AfterLeave::Reserve,
        },
    );
    assert_eq!(log.sealed_changes(), [own, reserved]);
    assert_eq!(log.changes(), [left, joined_open, own, reserved]);
    // Two link changes after the last tick wait in the file, and in the log replayed, which
    // takes its next server input as the third before tick 4.
    serve(
        &mut log,
        ServerInput::Disconnected {
            player_slot: player_slot(0),
        },
    )
    .unwrap();
    serve(
        &mut log,
        ServerInput::Connected {
            player_slot: player_slot(0),
        },
    )
    .unwrap();

    // The file decodes to the same log, which replays to the same ticks and changes.
    log.reveal_seed(server_seed());
    let bytes = encoded(&log);
    let decoded = SessionLog::decode(&bytes).unwrap();
    assert_eq!(encoded(&decoded), bytes);
    let Recorded {
        log: replayed,
        applied,
    } = replayed(decoded);
    let ticks: [&[(u32, &[u8])]; 4] = [
        &[(0, b"p"), (1, b"x")],
        &[(0, b"q"), (1, b"y"), (1, b"z")],
        &[],
        &[(0, b"u")],
    ];
    assert_eq!(applied, per_tick(&ticks));
    assert_eq!(replayed.changes(), [left, joined_open, own, reserved]);
    let place = InputPlace {
        tick: Tick::new(4),
        index: 2,
    };
    assert_eq!(replayed.next_place(), place);
}

mod format;
mod journal;
mod segments;

impl SessionLog {
    /// The last segment's server seed, once the log is published.
    const fn revealed_seed(&self) -> Option<&ServerSeed> {
        self.revealed.as_ref()
    }
}

impl SessionLog {
    /// Logs `record`, with the server key's `signature` over it, as the record of the oldest
    /// checkpoint the log began and has none of yet, as many ticks after its boundary as it took:
    /// it must start that segment, at its tick, and carry the log's own state there, which a
    /// log file that starts at the checkpoint starts from. A refused record leaves the log
    /// unchanged.
    pub(crate) fn record_save(
        &mut self,
        record: Checkpoint,
        signature: &Signature,
        journal: Option<&mut Journal>,
    ) -> Result<(), CheckpointError> {
        let past = if journal.is_some() {
            Past::InJournal
        } else {
            Past::InLog
        };
        self.record_checkpoint(record, signature, journal, past)
    }
}
