use campfire_common::{MapName, PackageFingerprint, PlayerSlot, Ticks};
use campfire_mode::{PickError, PlayerSlotPickError, TeamPickError};
use campfire_protocol::{SeedChain, SegmentCount};
use campfire_test_packages::TestMode;
use campfire_values::Team;
use campfire_visibility::VisibilityDecodeError;

use super::*;

type Change = fn(&mut SessionTerms);

#[test]
fn the_rules_build_terms_of_the_packages_and_refuse_terms_of_others() {
    // The 3v3 runs from 20 to 60 Hz.
    let packages = TestMode::Moba3v3.packages();
    let rules = SessionRules::of(&packages);
    let key = XOnlyPublicKey::from_byte_array(&[8; 32]).unwrap();
    let commitment = SeedChain::new([7; 32], SegmentCount::MIN).commitment();
    let inputs = InputRules {
        max_lead: Ticks::new(5),
        max_payload_len: 256,
        max_per_tick: 2,
    };
    let plan = [
        PlayerSlotPlan::Player,
        PlayerSlotPlan::Bot,
        PlayerSlotPlan::Open,
    ];
    let terms = |hz| {
        let hz = NonZeroU32::new(hz).unwrap();
        let visibility = rules.visibility().settings();
        rules
            .terms(HostChoices {
                server_key: key,
                seed_commitment: commitment,
                tick_hz: hz,
                inputs,
                player_slots: plan.to_vec(),
                visibility,
                picks: &HostPicks::defaults(packages.data(), plan.len()),
            })
            .map(|offered| offered.terms)
    };
    for hz in [19, 61] {
        assert_eq!(
            terms(hz),
            Err(TermsError::TickRate(NonZeroU32::new(hz).unwrap()))
        );
    }
    assert!(terms(20).is_ok());
    let mut fixed = terms(60).unwrap();
    let dependencies: Vec<_> = packages.dependency_fingerprints().collect();
    assert_eq!(
        fixed,
        SessionTerms {
            server_key: key,
            tick_hz: NonZeroU32::new(60).unwrap(),
            inputs,
            seed_commitment: commitment,
            release: Version::ENGINE,
            mode: packages.fingerprint(),
            map: TestMode::Moba3v3.map(),
            dependencies,
            player_slots: plan.to_vec(),
            // The 3v3 sets no visibility: the defaults, which admit no spectator.
            visibility: Visibility::DEFAULT.encode(),
            // The 3v3 declares no option, and no choice of values.
            options: Vec::new(),
            player_slot_picks: Vec::new(),
            teams: vec![SlotTeams::NONE; plan.len()],
        }
    );
    assert!(fixed.dependencies.len() > 1, "the swap below reorders them");

    // The 3v3's teams have 6 player slots: a session plays 1 to 6 of them.
    let player_slots = |player_slots: u64| TermsError::PlayerSlots {
        player_slots,
        most: 6,
    };
    let changes: [(Change, TermsError); 15] = [
        // The least payload the engine's inputs need is 256 bytes: the fixture's terms hold it,
        // and a byte fewer is refused.
        (
            |terms| terms.inputs.max_payload_len = 255,
            TermsError::PayloadTooSmall {
                max: 255,
                least: 256,
            },
        ),
        (|terms| terms.player_slots.clear(), player_slots(0)),
        (
            |terms| terms.player_slots = vec![PlayerSlotPlan::Open; 7],
            player_slots(7),
        ),
        (
            |terms| terms.release = Version::new(0, 0, 9),
            TermsError::OtherRelease(Version::new(0, 0, 9)),
        ),
        (
            |terms| terms.mode = PackageFingerprint::new([0; 32]),
            TermsError::OtherMode,
        ),
        (
            |terms| terms.map = MapName::parse("other").unwrap(),
            TermsError::OtherMap,
        ),
        (
            |terms| terms.dependencies.swap(0, 1),
            TermsError::OtherDependencies,
        ),
        (
            |terms| terms.dependencies.truncate(1),
            TermsError::OtherDependencies,
        ),
        (
            |terms| terms.visibility.truncate(19),
            TermsError::Visibility(VisibilityDecodeError::Length(19)),
        ),
        // A player's resources to its allies, which the mode keeps to the owner, as it leaves
        // its host only the spectators' fog and what a player out of play sees: resources'
        // byte, the eighth.
        (|terms| terms.visibility[7] = 1, TermsError::OtherVisibility),
        // A pick of an option the mode does not declare.
        (
            |terms| terms.options.push(0),
            TermsError::Picks(HostPickError::Option(PickError::Count {
                given: 1,
                options: 0,
            })),
        ),
        // A player slot's pick of a choice of values the mode does not declare.
        (
            |terms| terms.player_slot_picks.push(0),
            TermsError::Picks(HostPickError::PlayerSlot(PlayerSlotPickError::Count {
                given: 1,
                expected: 0,
            })),
        ),
        // A team for a player slot past the plan's, a team past the 3v3's three, and the
        // camps, which hold no player.
        (
            |terms| terms.teams.push(SlotTeams::NONE),
            TermsError::Picks(HostPickError::Team(TeamPickError::Count {
                given: 4,
                expected: 3,
            })),
        ),
        (
            |terms| terms.teams[1] = 3,
            TermsError::Picks(HostPickError::Team(TeamPickError::Place {
                player_slot: PlayerSlot::new(1),
                place: 3,
            })),
        ),
        (
            |terms| terms.teams[1] = 2,
            TermsError::Picks(HostPickError::Team(TeamPickError::Most {
                team: DeclaredName::new("camps").unwrap(),
                most: 0,
            })),
        ),
    ];
    for (change, error) in changes {
        let mut other = fixed.clone();
        change(&mut other);
        assert_eq!(rules.check(&other), Err(error));
    }
    // What the mode leaves its host, and the spectators the host admits, any terms may set:
    // after the 19 kinds' bytes, the fog to `teams`, what a player out of play sees to
    // `spectators`, and 3 spectators.
    fixed.visibility[19..].copy_from_slice(&[1, 1, 3, 0, 0, 0]);
    let checked = rules.check(&fixed).unwrap();
    assert_eq!(checked.visibility.max_spectators(), 3);
    assert!(checked.picks.options.places().is_empty());
    assert!(checked.picks.player_slots.places().is_empty());
    assert_eq!(checked.picks.teams.places(), [SlotTeams::NONE; 3]);

    // The skirmish's three player teams hold up to 3 players each: a session opens 3 player
    // slots, and its host may plan up to 9, so 4 pass, two of them picked on `player_1`, the
    // others filling `player_2` and `player_3`; 10 are refused.
    let skirmish = TestMode::Skirmish.packages();
    let manifest = skirmish.manifest();
    assert_eq!((manifest.player_slots(), manifest.most_players()), (3, 9));
    let rules = SessionRules::of(&skirmish);
    let teamed = |teams: SlotTeams| {
        let player_slots = teams.places().len();
        rules.terms(HostChoices {
            server_key: key,
            seed_commitment: commitment,
            tick_hz: manifest.tick_hz.default(),
            inputs,
            player_slots: vec![PlayerSlotPlan::Player; player_slots],
            visibility: rules.visibility().settings(),
            picks: &HostPicks {
                teams,
                ..HostPicks::defaults(skirmish.data(), player_slots)
            },
        })
    };
    let picks = ["0=player_1", "1=player_1"].map(|pick| pick.parse().unwrap());
    let four = teamed(SlotTeams::named(&manifest.teams, 4, &picks).unwrap()).unwrap();
    assert_eq!(four.terms.teams, [0, 0, SlotTeams::NONE, SlotTeams::NONE]);
    let team = Team::new;
    let placed = four.checked.picks.teams.teams(&manifest.teams);
    assert_eq!(placed, Ok(vec![team(0), team(0), team(1), team(2)]));
    assert_eq!(
        teamed(SlotTeams::none(10)).err(),
        Some(TermsError::PlayerSlots {
            player_slots: 10,
            most: 9
        })
    );
}
