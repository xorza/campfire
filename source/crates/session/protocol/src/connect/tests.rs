use std::num::NonZeroU32;

use campfire_common::{MapName, PackageFingerprint, Ticks, Version};
use secp256k1::XOnlyPublicKey;

use super::*;
use crate::delegation::DelegationTerms;
use crate::delegation::error::ScopeError;
use crate::delegation::seed_contribution::SeedContribution;
use crate::harness::test_key::TestKey;
use crate::input_rules::InputRules;
use crate::player_slot_plan::PlayerSlotPlan;
use crate::seed_chain::SeedChain;
use crate::seed_chain::segment_count::SegmentCount;
use crate::session_id::SessionId;
use crate::signed;

const EXPIRATION: u64 = TestKey::NOW + 60;

fn terms() -> SessionTerms {
    SessionTerms {
        server_key: XOnlyPublicKey::from_byte_array(&[8; 32]).unwrap(),
        tick_hz: NonZeroU32::new(30).unwrap(),
        inputs: InputRules {
            max_lead: Ticks::new(30),
            max_payload_len: 64,
            max_per_tick: 4,
        },
        seed_commitment: SeedChain::new([6; 32], SegmentCount::MIN).commitment(),
        release: Version::new(0, 1, 0),
        mode: PackageFingerprint::new([5; 32]),
        map: MapName::parse("lane").unwrap(),
        dependencies: vec![PackageFingerprint::new([4; 32])],
        player_slots: vec![PlayerSlotPlan::Player],
        visibility: Vec::new(),
        options: Vec::new(),
        player_slot_picks: Vec::new(),
        teams: Vec::new(),
    }
}

/// A delegation from main key 1 to session key 2 in `terms`' session, with `change` applied to
/// its terms first.
fn delegation(change: impl FnOnce(&mut DelegationTerms)) -> Delegation {
    let terms = terms();
    let mut granted = DelegationTerms {
        session_key: TestKey::of(2).x_only_public_key().0,
        server_key: terms.server_key,
        session_id: terms.session_id(),
        seed_contribution: SeedContribution::new([3; 32]),
        expiration: EXPIRATION,
        name: None,
    };
    change(&mut granted);
    TestKey::delegation(TestKey::of(1), &granted)
}

#[test]
fn a_server_takes_only_an_answer_to_its_challenge_over_its_binding() {
    let challenge = ConnectChallenge::new([9; 32]);
    let binding = ChannelBinding::new([7; 32]);
    let answer = TestKey::signer(TestKey::of(2)).sign(&ConnectAnswer {
        challenge: &challenge,
        binding: &binding,
    });
    let good = delegation(|_| {});
    let check = |challenge: ConnectChallenge,
                 binding: ChannelBinding,
                 delegation: &Delegation,
                 answer: &Signature,
                 now: u64| {
        let to = ConnectAnswer {
            challenge: &challenge,
            binding: &binding,
        };
        to.check(&mut Verifier::new(), &terms(), delegation, answer, now)
    };
    assert_eq!(
        check(challenge, binding, &good, &answer, TestKey::NOW),
        Ok(())
    );
    // One second before the expiration still holds; at it, the delegation has expired.
    assert_eq!(
        check(challenge, binding, &good, &answer, EXPIRATION - 1),
        Ok(())
    );
    assert_eq!(
        check(challenge, binding, &good, &answer, EXPIRATION),
        Err(ConnectError::Expired)
    );

    let elsewhere = XOnlyPublicKey::from_byte_array(&[9; 32]).unwrap();
    let other_server = delegation(|granted| granted.server_key = elsewhere);
    let other_session = delegation(|granted| granted.session_id = SessionId::new([1; 32]));
    let other_key =
        delegation(|granted| granted.session_key = TestKey::of(3).x_only_public_key().0);
    for (delegation, error) in [
        (&other_server, ConnectError::Scope(ScopeError::OtherServer)),
        (
            &other_session,
            ConnectError::Scope(ScopeError::OtherSession),
        ),
        (&other_key, ConnectError::BadAnswer),
    ] {
        assert_eq!(
            check(challenge, binding, delegation, &answer, TestKey::NOW),
            Err(error)
        );
    }
    // An answer given to another challenge, or over another TLS session's binding, as a relay
    // between two sessions gives, is refused.
    let relayed = TestKey::signer(TestKey::of(2)).sign(&ConnectAnswer {
        challenge: &ConnectChallenge::new([10; 32]),
        binding: &binding,
    });
    let other_session = ChannelBinding::new([8; 32]);
    assert_eq!(
        check(challenge, binding, &good, &relayed, TestKey::NOW),
        Err(ConnectError::BadAnswer)
    );
    assert_eq!(
        check(challenge, other_session, &good, &answer, TestKey::NOW),
        Err(ConnectError::BadAnswer)
    );

    // The signed message is the domain, the challenge and the binding, end to end.
    let mut message = Vec::new();
    let answer = ConnectAnswer {
        challenge: &challenge,
        binding: &binding,
    };
    signed::write_message(&answer, &mut message);
    assert_eq!(&message[..19], b"campfire/connect/v2");
    assert_eq!(
        (&message[19..51], &message[51..]),
        (&[9; 32][..], &[7; 32][..])
    );
}
