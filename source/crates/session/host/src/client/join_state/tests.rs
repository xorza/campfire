use std::num::NonZeroU32;

use campfire_codec::Binary;
use campfire_common::{PackageFingerprint, Version};
use campfire_mode::HostPicks;
use campfire_protocol::internals::TestKey;
use campfire_protocol::{
    ConnectChallenge, InputHash, InputSeq, MainKey, PlayerSlotPlan, PublicKey, Receipt, SeedChain,
    SegmentCount,
};
use campfire_runner::{HostChoices, TermsError};
use campfire_test_packages::TestMode;

use super::*;
use crate::messages::match_start::ChainHead;

const TICK_HZ: NonZeroU32 = NonZeroU32::new(30).unwrap();

type Change = fn(&mut SessionTerms);

/// The packages of the lane mode, which runs at 30 Hz only.
fn lane() -> ModePackages {
    TestMode::Lane.packages()
}

/// The x-only key of `TestKey::of(secret)`.
fn x_only(secret: u8) -> PublicKey {
    TestKey::public(&TestKey::of(secret))
}

/// The channel binding of the client's link.
const BINDING: ChannelBinding = ChannelBinding::new([3; 32]);

/// A client of the lane mode, main key 1, that means to reach the remote server of key 8 at
/// `tick_hz`.
fn waiting(tick_hz: NonZeroU32) -> JoinState {
    JoinState::waiting(Arc::new(lane()), tick_hz)
}

/// Session key 2, whose randomness is all 6s.
fn signer() -> Signer {
    TestKey::signer_with(TestKey::of(2), 6)
}

/// Terms the client can play, with `change` applied.
fn offer(change: impl FnOnce(&mut SessionTerms)) -> SessionOffer {
    let packages = lane();
    let rules = SessionRules::of(&packages);
    let (mut terms, _) = rules
        .terms(HostChoices {
            server_key: x_only(8),
            seed_commitment: SeedChain::new([7; 32], SegmentCount::MIN).commitment(),
            tick_hz: TICK_HZ,
            inputs: InputRules::LAN,
            player_slots: vec![PlayerSlotPlan::Player; 2],
            visibility: rules.visibility().settings(),
            picks: &HostPicks::defaults(packages.data(), 2),
        })
        .unwrap()
        .into_parts();
    change(&mut terms);
    SessionOffer {
        terms,
        times: SessionTimes::DEFAULT,
        challenge: ConnectChallenge::new([9; 32]),
    }
}

/// The clock of a match whose sim tick `first` is the stack's tick `start`.
const fn clock(start: u32, first: u64) -> MatchClock {
    match MatchClock::new(NetTick::new(start), Tick::new(first)) {
        Ok(clock) => clock,
        Err(_) => panic!("a first under the latest"),
    }
}

/// The root the server names for a new chain.
const ROOT: InputHash = InputHash::new([3; 32]);

/// The start of the match in player slot 1, of team 1, at sim tick 0, network tick 40, with a new
/// chain from `ROOT`.
const START: MatchStart = MatchStart {
    clock: clock(40, 0),
    player_slot: PlayerSlot::new(1),
    team: Team::new(1),
    chain: PlayerSlotChain::New { root: ROOT },
    loaded: false,
};

#[test]
fn a_client_joins_only_the_session_its_server_offers_and_it_can_play() {
    let mut signer = signer();
    let other_rate = NonZeroU32::new(60).unwrap();
    let cases: [(NonZeroU32, Change, TermsMismatch); 6] = [
        (
            TICK_HZ,
            |terms| terms.server_key = x_only(9),
            TermsMismatch::OtherServer,
        ),
        (
            TICK_HZ,
            |terms| terms.release = Version::new(0, 0, 9),
            TermsMismatch::Terms(TermsError::OtherRelease(Version::new(0, 0, 9))),
        ),
        (
            TICK_HZ,
            |terms| terms.mode = PackageFingerprint::new([0; 32]),
            TermsMismatch::Terms(TermsError::OtherMode),
        ),
        (
            TICK_HZ,
            |terms| terms.dependencies.clear(),
            TermsMismatch::Terms(TermsError::OtherDependencies),
        ),
        // The listing names 60 Hz, and the lane mode does not run at it.
        (
            other_rate,
            |terms| terms.tick_hz = NonZeroU32::new(60).unwrap(),
            TermsMismatch::Terms(TermsError::TickRate(other_rate)),
        ),
        // The mode runs at 30 Hz, and the listing names 60.
        (other_rate, |_| {}, TermsMismatch::OtherTickRate),
    ];
    for (pinned, change, mismatch) in cases {
        let mut state = waiting(pinned);
        assert_eq!(
            state.answer(&offer(change), &BINDING, &mut signer, TestKey::NOW),
            Some(Err(mismatch.clone()))
        );
        assert_eq!(state.refusal(), Some(&mismatch));
        // A refused client answers no later offer, and starts no match.
        assert_eq!(
            state.answer(&offer(|_| {}), &BINDING, &mut signer, TestKey::NOW),
            None
        );
        assert_eq!(state.start(START, Hosting::Remote), StartEffect::No);
    }

    // A fitting offer: the delegation names the offered session, lets session key 2 sign until a
    // day after now, and carries the contribution the entropy gave; the answer passes the
    // server's check.
    let mut state = waiting(TICK_HZ);
    assert_eq!(
        state.start(START, Hosting::Remote),
        StartEffect::No,
        "no match starts before the answer"
    );
    let offer = offer(|_| {});
    let join = state
        .answer(&offer, &BINDING, &mut signer, TestKey::NOW)
        .unwrap()
        .unwrap();
    assert_eq!(
        state.answer(&offer, &BINDING, &mut signer, TestKey::NOW),
        None,
        "the client answers once"
    );
    let delegation = Delegation::parse(&join.delegation).unwrap();
    let granted = delegation.terms();
    assert_eq!(granted.session_id, offer.terms.session_id());
    assert_eq!(granted.session_key, TestKey::public(&TestKey::of(2)));
    assert_eq!(
        delegation.main_key(),
        &MainKey::new(TestKey::public(&TestKey::of(1)).to_bytes())
    );
    assert_eq!(
        (granted.seed_contribution, granted.expiration),
        (SeedContribution::new([6; 32]), TestKey::NOW + 86_400)
    );
    let check = |binding| {
        let answer = ConnectAnswer {
            challenge: &offer.challenge,
            binding: &binding,
        };
        answer.check(
            &mut Verifier::new(),
            &offer.terms,
            &delegation,
            &join.answer,
            TestKey::NOW,
        )
    };
    assert_eq!(check(BINDING), Ok(()));
    assert!(check(ChannelBinding::new([4; 32])).is_err());
    assert_eq!(state.playing_clock(), None);
    assert_eq!((state.player_slot(), state.team()), (None, None));
    assert_eq!(state.sim_tick(Some(NetTick::new(42))), None);

    // The match starts once: sim tick 0 is network tick 40, and the player's chain in player slot 1
    // starts from the delegation's id.
    assert_eq!(
        state.start(START, Hosting::Remote),
        StartEffect::Playing { discarded: 0 }
    );
    assert_eq!(state.start(START, Hosting::Remote), StartEffect::No);
    assert_eq!(
        (state.player_slot(), state.team()),
        (Some(PlayerSlot::new(1)), Some(Team::new(1)))
    );
    let clock = state.playing_clock().unwrap();
    assert_eq!(
        [39, 40, 42].map(|tick| clock.sim_tick(NetTick::new(tick))),
        [None, Some(Tick::new(0)), Some(Tick::new(2))]
    );
    // The client runs the clock's tick once its timeline syncs.
    assert_eq!(state.sim_tick(Some(NetTick::new(42))), Some(Tick::new(2)));
    assert_eq!(state.sim_tick(None), None);
    let playing = state.playing_mut().unwrap();
    assert_eq!(playing.member.session.id, offer.terms.session_id());
    assert_eq!(playing.chain, InputChain::new(PlayerSlot::new(1), ROOT));
}

/// A client that played: its chain in player slot 1 holds the inputs of `payloads`, stamped 0; with
/// the heads after each and the delegation it answered with.
fn played(payloads: &[&[u8]]) -> (JoinState, Signer, Vec<InputHash>, Delegation) {
    let mut signer = signer();
    let mut state = waiting(TICK_HZ);
    let join = state
        .answer(&offer(|_| {}), &BINDING, &mut signer, TestKey::NOW)
        .unwrap()
        .unwrap();
    state.start(START, Hosting::Remote);
    let playing = state.playing_mut().unwrap();
    let mut heads = vec![playing.chain.head()];
    for &payload in payloads {
        playing.extend(Tick::new(0), payload);
        heads.push(playing.chain.head());
    }
    (
        state,
        signer,
        heads,
        Delegation::parse(&join.delegation).unwrap(),
    )
}

#[test]
fn a_client_whose_link_failed_takes_its_chain_up_again_from_the_servers_copy() {
    // Its link fails 10 s into its clock: it tries again after a wait drawn below 1 s, here all
    // of it but a nanosecond.
    let (mut state, mut signer, heads, delegation) = played(&[b"a", b"b", b"c"]);
    let lost = Duration::from_secs(10);
    assert_eq!(state.lose(lost, [0xFF; 32]), LinkLoss::Rejoining);
    assert!(state.is_rejoining() && state.playing_clock().is_none());
    assert_eq!(state.lose(lost, [0xFF; 32]), LinkLoss::Nothing);
    let at = |nanos| lost + Duration::from_nanos(nanos);
    assert_eq!(state.retry(at(999_999_998), [0; 32]), Retry::Wait);
    assert_eq!(state.retry(at(999_999_999), [0; 32]), Retry::Connect);
    // The next wait, drawn as 0, is none.
    assert_eq!(state.retry(at(999_999_999), [0; 32]), Retry::Connect);

    // An offer of the same session: it answers with its own delegation, which has not expired.
    let join = state
        .answer(&offer(|_| {}), &BINDING, &mut signer, TestKey::NOW)
        .unwrap()
        .unwrap();
    assert_eq!(join.delegation, delegation.json());
    // The server's copy holds 2 of its 3 inputs: the third never applies, and the chain goes on
    // from the second, at sim tick 500, network tick 7. The log holds its last stamp, 503.
    let head = ChainHead {
        next_seq: InputSeq::new(2),
        head: heads[2],
        last_stamp: Some(Tick::new(503)),
    };
    let resumed = MatchStart {
        clock: clock(7, 500),
        chain: PlayerSlotChain::Held(head),
        ..START
    };
    assert_eq!(
        state.start(resumed, Hosting::Remote),
        StartEffect::Playing { discarded: 1 }
    );
    let playing = state.playing().unwrap();
    assert_eq!(
        playing.chain,
        InputChain::resume(PlayerSlot::new(1), heads[2], InputSeq::new(2))
    );
    assert_eq!(
        playing.clock.sim_tick(NetTick::new(8)),
        Some(Tick::new(501))
    );
    // Its next input, predicted in 501, takes the log's last stamp, 503, as the log refuses a
    // stamp that goes back; one predicted past it, in 504, keeps its own.
    assert_eq!(playing.stamp(Tick::new(501)), Tick::new(503));
    assert_eq!(playing.stamp(Tick::new(504)), Tick::new(504));

    // Its player slot was given up and joined again: the server names a new chain's root, which the
    // client starts from whatever its history.
    assert_eq!(state.lose(lost, [0; 32]), LinkLoss::Rejoining);
    state
        .answer(&offer(|_| {}), &BINDING, &mut signer, TestKey::NOW)
        .unwrap()
        .unwrap();
    let rejoined = InputHash::new([4; 32]);
    let again = MatchStart {
        chain: PlayerSlotChain::New { root: rejoined },
        ..resumed
    };
    assert_eq!(
        state.start(again, Hosting::Remote),
        StartEffect::Playing { discarded: 0 }
    );
    let playing = state.playing_mut().unwrap();
    assert_eq!(playing.chain, InputChain::new(PlayerSlot::new(1), rejoined));
    let heads: Vec<_> = [b"d", b"e", b"f"]
        .into_iter()
        .map(|payload| {
            playing.extend(Tick::new(504), payload);
            playing.chain.head()
        })
        .collect();

    // Again: a server whose copy is not the client's own ends it.
    assert_eq!(state.lose(lost, [0; 32]), LinkLoss::Rejoining);
    state
        .answer(&offer(|_| {}), &BINDING, &mut signer, TestKey::NOW)
        .unwrap()
        .unwrap();
    let rewritten = ChainHead {
        next_seq: InputSeq::new(1),
        head: heads[1],
        last_stamp: None,
    };
    let start = MatchStart {
        chain: PlayerSlotChain::Held(rewritten),
        ..resumed
    };
    assert_eq!(state.start(start, Hosting::Remote), StartEffect::Rewritten);
    assert_eq!(state.loss(), Some(Loss::Rewritten));
}

#[test]
fn a_start_outside_the_answered_terms_stops_the_client() {
    // The terms play 2 player slots and the lane mode has its teams: the last player slot in
    // the last team plays, and a player slot or a team one past the last stops the client, as
    // the largest of each does.
    let teams = u8::try_from(lane().manifest().teams.len()).unwrap();
    let unfit = (StartEffect::Unfit, Some(Loss::StartUnfit));
    let cases = [
        (1, teams - 1, (StartEffect::Playing { discarded: 0 }, None)),
        (2, teams - 1, unfit),
        (1, teams, unfit),
        (u32::MAX, 0, unfit),
        (0, u8::MAX, unfit),
    ];
    for (player_slot, team, (effect, loss)) in cases {
        let mut state = waiting(TICK_HZ);
        state
            .answer(&offer(|_| {}), &BINDING, &mut signer(), TestKey::NOW)
            .unwrap()
            .unwrap();
        let start = MatchStart {
            player_slot: PlayerSlot::new(player_slot),
            team: Team::new(team),
            ..START
        };
        let case = (player_slot, team);
        assert_eq!(state.start(start, Hosting::Remote), effect, "{case:?}");
        assert_eq!(state.loss(), loss, "{case:?}");
        assert_eq!(state.playing().is_some(), loss.is_none(), "{case:?}");
    }
}

#[test]
fn a_client_renews_an_expiring_delegation_and_gives_up_past_the_servers_times() {
    // A day after the join, its delegation expires within the margin: the client answers with a
    // new delegation, by its main key, of a new session key.
    let (mut state, mut signer, _, delegation) = played(&[b"a"]);
    let later = TestKey::NOW + 86_400 - 60;
    assert_eq!(state.lose(Duration::ZERO, [0; 32]), LinkLoss::Rejoining);
    let join = state
        .answer(&offer(|_| {}), &BINDING, &mut signer, later)
        .unwrap()
        .unwrap();
    let renewed = Delegation::parse(&join.delegation).unwrap();
    assert_eq!(renewed.main_key(), delegation.main_key());
    assert_ne!(renewed.terms().session_key, delegation.terms().session_key);
    assert_eq!(renewed.terms().session_key, signer.public_key());
    assert_eq!(
        renewed.terms().expiration,
        TestKey::NOW + 86_400 - 60 + 86_400
    );

    // An offer of another session ends it.
    let (mut state, mut signer, _, _) = played(&[]);
    state.lose(Duration::ZERO, [0; 32]);
    let other = offer(|terms| terms.inputs.max_payload_len += 1);
    assert_eq!(
        state.answer(&other, &BINDING, &mut signer, TestKey::NOW),
        Some(Err(TermsMismatch::OtherSession))
    );

    // Past the grace period and the restore window, 3 minutes, since its link failed, it stops.
    let (mut state, _, _, _) = played(&[]);
    state.lose(Duration::ZERO, [0; 32]);
    assert_eq!(
        state.retry(Duration::from_secs(180), [0; 32]),
        Retry::Connect
    );
    let past = Duration::from_secs(180) + Duration::from_nanos(1);
    assert_eq!(state.retry(past, [0; 32]), Retry::GiveUp);
    assert_eq!(state.loss(), Some(Loss::GaveUp));

    // The longest times a server can offer, 2³² − 1 s each, sum to 8 589 934 590 s, which no
    // clock overflows: a client whose link failed a second into its clock tries through the last
    // of them, and stops a second later.
    let longest = SessionTimes::new(u32::MAX, u32::MAX);
    assert_eq!(longest.patience(), Duration::from_secs(8_589_934_590));
    assert_eq!(longest.grace(), Duration::from_secs(4_294_967_295));
    assert_eq!(longest.restore_window(), longest.grace());
    let mut state = waiting(TICK_HZ);
    let offered = SessionOffer {
        times: longest,
        ..offer(|_| {})
    };
    state
        .answer(&offered, &BINDING, &mut signer, TestKey::NOW)
        .unwrap()
        .unwrap();
    state.start(START, Hosting::Remote);
    let lost = Duration::from_secs(1);
    state.lose(lost, [0; 32]);
    let last = lost + Duration::from_secs(8_589_934_590);
    assert_eq!(state.retry(last, [0; 32]), Retry::Connect);
    assert_eq!(
        state.retry(last + Duration::from_secs(1), [0; 32]),
        Retry::GiveUp
    );

    // A link that fails before any offer stops the client at once.
    let mut state = waiting(TICK_HZ);
    assert_eq!(
        state.lose(Duration::ZERO, [0; 32]),
        LinkLoss::Stopped(Loss::LinkFailed)
    );
}

#[test]
fn a_held_chain_decodes_up_to_the_last_seq_and_goes_on_from_it() {
    // The server's copy of the chain holds 2⁶² inputs, the most a start decodes; one more does
    // not decode.
    let held = |next_seq| MatchStart {
        chain: PlayerSlotChain::Held(ChainHead {
            next_seq,
            head: ROOT,
            last_stamp: None,
        }),
        ..START
    };
    let decoded = |start: &MatchStart| Binary::decode::<MatchStart>(&Binary::encode(start)).ok();
    let last = held(InputSeq::LIMIT);
    assert_eq!(decoded(&last), Some(last));
    assert_eq!(decoded(&held(InputSeq::LIMIT.next())), None);
    // A client with no history of its own goes on from it: its next input has seq 2⁶², and the
    // one after it the seq past it.
    let mut state = waiting(TICK_HZ);
    state
        .answer(&offer(|_| {}), &BINDING, &mut signer(), TestKey::NOW)
        .unwrap()
        .unwrap();
    assert_eq!(
        state.start(last, Hosting::Remote),
        StartEffect::Playing { discarded: 0 }
    );
    let playing = state.playing_mut().unwrap();
    assert_eq!(playing.chain.next_seq().get(), 1 << 62);
    playing.extend(Tick::new(0), b"a");
    assert_eq!(playing.chain.next_seq().get(), (1 << 62) + 1);
}

/// `receipt` with the server key's signature over it.
fn signed(receipt: Receipt) -> SignedReceipt {
    let server = TestKey::of(8);
    SignedReceipt {
        receipt,
        signature: TestKey::signer(server).sign(&receipt),
    }
}

/// A client that played inputs a, b and c, seqs 0, 1 and 2, `heads[n]` the head after the first
/// `n` of them; with a receipt of b, seq 1, at tick 5.
fn receipted() -> (JoinState, Signer, Vec<InputHash>, Delegation, Receipt) {
    let (state, signer, heads, delegation) = played(&[b"a", b"b", b"c"]);
    let receipt = Receipt {
        session_id: offer(|_| {}).terms.session_id(),
        player_slot: PlayerSlot::new(1),
        delegation: *delegation.id(),
        tick: Tick::new(5),
        seq: InputSeq::new(1),
        head: heads[2],
    };
    (state, signer, heads, delegation, receipt)
}

#[test]
fn a_client_refuses_a_receipt_not_signed_over_its_own_chain() {
    let mut verifier = Verifier::new();
    let (mut state, _, heads, _, receipt) = receipted();
    assert_eq!(
        waiting(TICK_HZ).take_receipt(&signed(receipt), &mut verifier),
        Err(ReceiptRefusal::NotPlaying)
    );
    let forged = SignedReceipt {
        signature: signed(Receipt {
            seq: InputSeq::new(0),
            ..receipt
        })
        .signature,
        ..signed(receipt)
    };
    let refused = [
        (forged, ReceiptRefusal::BadSignature),
        (
            signed(Receipt {
                session_id: SessionId::new([1; 32]),
                ..receipt
            }),
            ReceiptRefusal::Other,
        ),
        (
            signed(Receipt {
                player_slot: PlayerSlot::new(0),
                ..receipt
            }),
            ReceiptRefusal::Other,
        ),
        (
            signed(Receipt {
                delegation: DelegationId::new([0; 32]),
                ..receipt
            }),
            ReceiptRefusal::Other,
        ),
        (
            signed(Receipt {
                head: heads[1],
                ..receipt
            }),
            ReceiptRefusal::OtherHead,
        ),
        // Seq 3 is past the chain's last input.
        (
            signed(Receipt {
                seq: InputSeq::new(3),
                head: heads[3],
                ..receipt
            }),
            ReceiptRefusal::OtherHead,
        ),
        // The last seq a receipt decodes with, 2⁶².
        (
            signed(Receipt {
                seq: InputSeq::LIMIT,
                ..receipt
            }),
            ReceiptRefusal::OtherHead,
        ),
    ];
    for (receipt, refusal) in refused {
        assert_eq!(state.take_receipt(&receipt, &mut verifier), Err(refusal));
    }
    assert_eq!(state.receipt(), None);
}

#[test]
fn only_a_client_of_a_local_server_takes_a_loaded_chain_as_the_server_holds_it() {
    // After a load, the server's chain stands at seq 1 with a head that is not the client's own
    // there, heads[1]: a local server's word of the load ends the match, its link kept, and its
    // chain is taken, its 2 inputs after seq 1 never apply and its receipt is dropped. Any other
    // server's word is not taken, and the chain it gives after the client's link failed was
    // rewritten.
    let mut verifier = Verifier::new();
    for hosting in [Hosting::Local, Hosting::Remote] {
        let (mut state, mut signer, heads, _, receipt) = receipted();
        state.take_receipt(&signed(receipt), &mut verifier).unwrap();
        let local = hosting == Hosting::Local;
        assert_eq!(state.load(hosting), local);
        assert_eq!(state.playing().is_none(), local);
        if !local {
            state.lose(Duration::ZERO, [0; 32]);
        }
        state
            .answer(&offer(|_| {}), &BINDING, &mut signer, TestKey::NOW)
            .unwrap()
            .unwrap();
        let loaded = MatchStart {
            chain: PlayerSlotChain::Held(ChainHead {
                next_seq: InputSeq::new(1),
                head: heads[3],
                last_stamp: None,
            }),
            loaded: true,
            ..START
        };
        if hosting == Hosting::Local {
            assert_eq!(
                state.start(loaded, hosting),
                StartEffect::Playing { discarded: 2 }
            );
            let playing = state.playing().unwrap();
            assert_eq!(
                playing.chain,
                InputChain::resume(PlayerSlot::new(1), heads[3], InputSeq::new(1))
            );
            assert_eq!(state.receipt(), None);
        } else {
            assert_eq!(state.start(loaded, hosting), StartEffect::Rewritten);
        }
    }
}

#[test]
fn a_client_keeps_its_newest_receipt_through_a_rejoin_and_a_renewal() {
    let mut verifier = Verifier::new();
    let (mut state, mut signer, heads, delegation, receipt) = receipted();
    // Seq 1 is kept; seq 1 again, as a restored server gives it at a later tick, is kept in its
    // place, and with another head refused; seq 0 is older; seq 2 replaces it.
    assert_eq!(state.take_receipt(&signed(receipt), &mut verifier), Ok(()));
    assert_eq!(state.receipt(), Some(&signed(receipt)));
    let again = Receipt {
        tick: Tick::new(9),
        ..receipt
    };
    assert_eq!(state.take_receipt(&signed(again), &mut verifier), Ok(()));
    assert_eq!(state.receipt(), Some(&signed(again)));
    let other = Receipt {
        head: heads[1],
        ..again
    };
    assert_eq!(
        state.take_receipt(&signed(other), &mut verifier),
        Err(ReceiptRefusal::OtherHead)
    );
    let first = Receipt {
        seq: InputSeq::new(0),
        head: heads[1],
        ..receipt
    };
    assert_eq!(
        state.take_receipt(&signed(first), &mut verifier),
        Err(ReceiptRefusal::Older)
    );
    let third = Receipt {
        tick: Tick::new(6),
        seq: InputSeq::new(2),
        head: heads[3],
        ..receipt
    };
    assert_eq!(state.take_receipt(&signed(third), &mut verifier), Ok(()));
    assert_eq!(state.receipt(), Some(&signed(third)));

    // A day on, the link fails: the client keeps the receipt while it tries again, renews its
    // delegation, and resumes from the server's copy of all three inputs.
    let failed = Duration::from_secs(10);
    assert_eq!(state.lose(failed, [0; 32]), LinkLoss::Rejoining);
    assert_eq!(state.receipt(), Some(&signed(third)));
    let join = state
        .answer(
            &offer(|_| {}),
            &BINDING,
            &mut signer,
            TestKey::NOW + 86_400 - 60,
        )
        .unwrap()
        .unwrap();
    let renewed = Delegation::parse(&join.delegation).unwrap();
    assert_ne!(delegation.id(), renewed.id());
    let resumed = MatchStart {
        chain: PlayerSlotChain::Held(ChainHead {
            next_seq: InputSeq::new(3),
            head: heads[3],
            last_stamp: None,
        }),
        ..START
    };
    assert_eq!(
        state.start(resumed, Hosting::Remote),
        StartEffect::Playing { discarded: 0 }
    );
    assert_eq!(state.receipt(), Some(&signed(third)));

    // Inputs d and e, seqs 3 and 4: a receipt names the renewed delegation, or the one it renewed,
    // which signed the inputs before it; no other.
    let playing = state.playing_mut().unwrap();
    playing.extend(Tick::new(0), b"d");
    let fourth = Receipt {
        seq: InputSeq::new(3),
        head: playing.chain.head(),
        ..third
    };
    let stranger = Receipt {
        delegation: DelegationId::new([0; 32]),
        ..fourth
    };
    assert_eq!(
        state.take_receipt(&signed(stranger), &mut verifier),
        Err(ReceiptRefusal::Other)
    );
    assert_eq!(state.take_receipt(&signed(fourth), &mut verifier), Ok(()));
    let playing = state.playing_mut().unwrap();
    playing.extend(Tick::new(0), b"e");
    let fifth = Receipt {
        delegation: *renewed.id(),
        seq: InputSeq::new(4),
        head: playing.chain.head(),
        ..fourth
    };
    assert_eq!(state.take_receipt(&signed(fifth), &mut verifier), Ok(()));

    // The history forgot every head before the receipt's: a server whose copy holds fewer
    // inputs than it named rewrote the chain.
    assert_eq!(state.lose(failed, [0; 32]), LinkLoss::Rejoining);
    state
        .answer(&offer(|_| {}), &BINDING, &mut signer, TestKey::NOW)
        .unwrap()
        .unwrap();
    let start = MatchStart {
        chain: PlayerSlotChain::Held(ChainHead {
            next_seq: InputSeq::new(4),
            head: fourth.head,
            last_stamp: None,
        }),
        ..START
    };
    assert_eq!(state.start(start, Hosting::Remote), StartEffect::Rewritten);
}

#[test]
fn a_client_that_left_takes_a_receipt_until_its_link_closes() {
    // The player leaves after inputs a, b and c; the receipt of c, seq 2, which the server sent
    // before it took the leave, comes after it: the client keeps it, as the newest. Once the
    // link closes, it takes none.
    let mut verifier = Verifier::new();
    let (mut state, _, heads, _, receipt) = receipted();
    state.take_receipt(&signed(receipt), &mut verifier).unwrap();
    state.leave();
    assert!(state.is_left());
    let last = Receipt {
        seq: InputSeq::new(2),
        head: heads[3],
        ..receipt
    };
    assert_eq!(state.take_receipt(&signed(last), &mut verifier), Ok(()));
    assert_eq!(state.receipt(), Some(&signed(last)));
    assert_eq!(state.lose(Duration::ZERO, [0; 32]), LinkLoss::Nothing);
    assert!(state.is_left());
    assert_eq!(
        state.take_receipt(&signed(last), &mut verifier),
        Err(ReceiptRefusal::NotPlaying)
    );
    // A client that leaves before it plays holds no chain to take one of.
    let mut early = waiting(TICK_HZ);
    early.leave();
    assert_eq!(
        early.take_receipt(&signed(last), &mut verifier),
        Err(ReceiptRefusal::NotPlaying)
    );
}

#[test]
fn a_spectator_tells_the_teams_it_chose_once_and_each_join_carries_them() {
    let (west, east) = (Team::new(0), Team::new(1));
    let both = TeamSet::from([west, east]);
    let mut state = waiting(TICK_HZ);
    state.player.role = JoinRole::Watch {
        teams: TeamSet::ALL,
    };
    let mut signer = signer();
    let answer = |state: &mut JoinState, signer: &mut Signer| {
        let join = state.answer(&offer(|_| {}), &BINDING, signer, TestKey::NOW);
        join.unwrap().unwrap().role
    };
    let start = WatchStart {
        clock: clock(40, 0),
    };

    // A choice before the join goes with it; the server then holds it as the client watches.
    state.choose_teams(TeamSet::from([west]));
    assert_eq!((state.watched_teams(), state.untold_teams()), (None, None));
    let watched = JoinRole::Watch {
        teams: TeamSet::from([west]),
    };
    assert_eq!(answer(&mut state, &mut signer), watched);
    assert!(state.watch(start));
    assert_eq!(state.watched_teams(), Some(TeamSet::from([west])));
    assert_eq!(state.untold_teams(), None);

    // The same choice again tells nothing; a new one tells once.
    state.choose_teams(TeamSet::from([west]));
    assert_eq!(state.untold_teams(), None);
    state.choose_teams(both);
    assert_eq!(state.untold_teams(), Some(both));
    assert_eq!(state.untold_teams(), None);

    // A choice while the link is down waits for the next join, which carries it.
    assert_eq!(state.lose(Duration::ZERO, [0; 32]), LinkLoss::Rejoining);
    state.choose_teams(TeamSet::from([east]));
    assert_eq!((state.watched_teams(), state.untold_teams()), (None, None));
    let watched = JoinRole::Watch {
        teams: TeamSet::from([east]),
    };
    assert_eq!(answer(&mut state, &mut signer), watched);
    assert!(state.watch(start));
    assert_eq!(state.watched_teams(), Some(TeamSet::from([east])));
    assert_eq!(state.untold_teams(), None);

    // A load ends the watch, its link kept, and the join that follows carries the choice too.
    assert!(state.load(Hosting::Local));
    assert_eq!(state.watched_teams(), None);
    assert_eq!(answer(&mut state, &mut signer), watched);
    assert!(state.watch(start));
    assert_eq!(state.watched_teams(), Some(TeamSet::from([east])));
}

#[test]
#[should_panic(expected = "a client that plays chooses no teams")]
fn a_player_chooses_no_teams() {
    waiting(TICK_HZ).choose_teams(TeamSet::ALL);
}

#[test]
fn a_client_keeps_its_newest_heads_and_stops_on_a_copy_of_its_chain_before_them() {
    // The LAN terms at 30 Hz keep 4 × 30 × 60 = 7,200 heads: of 7,202 inputs, the window starts
    // after the first 2, at seq 2, whose head is its base.
    let mut verifier = Verifier::new();
    let (mut state, mut signer, heads, delegation) = played(&vec![b"a".as_slice(); 7202]);
    let receipt = |seq: u64| {
        signed(Receipt {
            session_id: offer(|_| {}).terms.session_id(),
            player_slot: PlayerSlot::new(1),
            delegation: *delegation.id(),
            tick: Tick::new(5),
            seq: InputSeq::new(seq),
            head: heads[usize::try_from(seq).unwrap() + 1],
        })
    };
    // A receipt of seq 0 names a head the window let go.
    assert_eq!(
        state.take_receipt(&receipt(0), &mut verifier),
        Err(ReceiptRefusal::Forgotten)
    );
    // A server whose copy holds 7,201 of the inputs, the last in the window but one: the client
    // goes on from it, and the last input never applies.
    let lost = Duration::from_secs(10);
    let rejoin = |state: &mut JoinState, signer: &mut Signer, next_seq: u64| {
        assert_eq!(state.lose(lost, [0; 32]), LinkLoss::Rejoining);
        state
            .answer(&offer(|_| {}), &BINDING, signer, TestKey::NOW)
            .unwrap()
            .unwrap();
        let head = ChainHead {
            next_seq: InputSeq::new(next_seq),
            head: heads[usize::try_from(next_seq).unwrap()],
            last_stamp: Some(Tick::new(0)),
        };
        let start = MatchStart {
            chain: PlayerSlotChain::Held(head),
            ..START
        };
        state.start(start, Hosting::Remote)
    };
    assert_eq!(
        rejoin(&mut state, &mut signer, 7201),
        StartEffect::Playing { discarded: 1 }
    );
    // A server whose copy holds 1 input, before the window and after the chain's start, which no
    // receipt moved: the client cannot check it, and stops.
    assert_eq!(rejoin(&mut state, &mut signer, 1), StartEffect::Forgotten);
    assert_eq!(state.loss(), Some(Loss::Forgotten));
}
