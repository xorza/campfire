use std::collections::BTreeMap;
use std::num::NonZeroU32;

use campfire_capabilities::Release;
use campfire_common::{DeclaredName, Version};
use campfire_mode::{
    ChoiceData, HostPickError, HostPicks, MapPlays, OptionData, OptionPicks, PlayerSlotPicks,
    SlotTeams,
};
use campfire_package::ModePackages;
use campfire_protocol::{InputRules, PlayerSlotPlan, PublicKey, SeedCommitment, SessionTerms};
use campfire_visibility::{ModeVisibility, Visibility};

use crate::session_rules::error::TermsError;

pub(crate) mod error;

/// What a session's host chooses of its terms beside what its mode's rules fix: the server's key,
/// the commitment to its seed chain, its tick rate, its input rules, how it opens each player slot,
/// its visibility, and the value it picked of each of the mode's options and of each player slot's
/// choices of values.
#[derive(Debug, Clone)]
pub struct HostChoices<'a> {
    pub server_key: PublicKey,
    pub seed_commitment: SeedCommitment,
    pub tick_hz: NonZeroU32,
    pub inputs: InputRules,
    pub player_slots: Vec<PlayerSlotPlan>,
    pub visibility: &'a Visibility,
    pub picks: &'a HostPicks,
}

/// What a check of terms gives: their visibility and their picks, each of what the mode admits.
/// Only a check makes one, and no holder changes one, so a holder holds terms a check admitted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckedTerms {
    visibility: Visibility,
    picks: HostPicks,
}

/// How a session on a map of players opens its player slots, and what it picks for each, as the
/// map's players fix them.
#[derive(Debug, Clone)]
pub struct MapPlayerSlots {
    pub plans: Vec<PlayerSlotPlan>,
    pub picks: HostPicks,
}

/// Terms a host offers, and what their check gives: only `SessionRules::terms` makes one, so its
/// check is of its terms.
#[derive(Debug, Clone)]
pub struct OfferedTerms {
    terms: SessionTerms,
    checked: CheckedTerms,
}

impl CheckedTerms {
    /// The terms' visibility.
    pub const fn visibility(&self) -> Visibility {
        self.visibility
    }

    /// The terms' picks.
    pub const fn picks(&self) -> &HostPicks {
        &self.picks
    }
}

impl OfferedTerms {
    /// The terms, and what their check gives, as their holder keeps them.
    pub fn into_parts(self) -> (SessionTerms, CheckedTerms) {
        (self.terms, self.checked)
    }
}

/// What a mode's packages fix of every session that plays them on this engine release: the mode
/// and its dependencies by their fingerprints, the map it loaded, the tick rates the mode runs
/// at, its visibility, of which the host sets only what the mode leaves it, and its options. A
/// server builds its terms by them, and the server, the client and the verifier check terms
/// against them, so the three agree on what a session of the packages is. It reads each fact
/// from the packages, which stay their one home, so a build copies nothing.
#[derive(Debug, Clone, Copy)]
pub struct SessionRules<'p> {
    packages: &'p ModePackages,
}

impl<'p> SessionRules<'p> {
    pub const fn of(packages: &'p ModePackages) -> Self {
        Self { packages }
    }

    /// The mode's options, of which a host picks values.
    pub fn options(&self) -> &'p BTreeMap<DeclaredName, OptionData> {
        &self.packages.data().options
    }

    /// The mode's choices, of whose listed values a host picks a player slot's.
    pub fn choices(&self) -> &'p BTreeMap<DeclaredName, ChoiceData> {
        &self.packages.data().choices
    }

    /// The plan and the picks of the player slots of a session on the map, when the map declares
    /// its players: a person's player slot as `person` plans it, every other a bot's, and each
    /// player's picks and team as the map fixes them (campaign.md, A map declares its players).
    pub fn map_players(&self, person: PlayerSlotPlan) -> Option<MapPlayerSlots> {
        let players = &self.packages.map().players;
        if players.is_empty() {
            return None;
        }
        let plans = players.iter().map(|player| match player.plays {
            MapPlays::Person => person,
            MapPlays::Nobody => PlayerSlotPlan::Bot,
        });
        let packages = self.packages;
        let picks = HostPicks::of_map(packages.data(), &packages.manifest().teams, players);
        Some(MapPlayerSlots {
            plans: plans.collect(),
            picks: picks.expect("the load checked the map's players' picks"),
        })
    }

    /// The mode's visibility, which a session's host may set again where the mode leaves it.
    pub fn visibility(&self) -> &'p ModeVisibility {
        &self.packages.data().visibility
    }

    /// The terms of a session by these rules and the host's `choices`, with what their check
    /// gives; an error when the mode does not run at their tick rate, when they plan no player
    /// slot or more than the mode's teams hold, and for a visibility the mode does not admit.
    pub fn terms(&self, choices: HostChoices<'_>) -> Result<OfferedTerms, TermsError> {
        let HostChoices {
            server_key,
            seed_commitment,
            tick_hz,
            inputs,
            player_slots,
            visibility,
            picks,
        } = choices;
        let terms = SessionTerms {
            server_key,
            tick_hz,
            inputs,
            seed_commitment,
            release: Version::ENGINE,
            mode: self.packages.fingerprint(),
            map: self.packages.map_name().clone(),
            dependencies: self.packages.dependency_fingerprints().collect(),
            player_slots,
            visibility: visibility.encode(),
            options: picks.options.places().to_vec(),
            player_slot_picks: picks.player_slots.places().to_vec(),
            teams: picks.teams.places().to_vec(),
        };
        let checked = self.check(&terms)?;
        Ok(OfferedTerms { terms, checked })
    }

    /// Whether `terms` name a session by these rules: of this release, of the mode, its map and the
    /// dependencies, in their order, at a rate the mode runs at, of a player slot at least and no
    /// more than the mode's teams hold, of a payload that holds every input the engine makes, and
    /// of a visibility and picks the mode admits, its teams among them, which it gives. The check is the one way to the
    /// terms' visibility and picks, so no reader takes them from terms unchecked.
    pub fn check(&self, terms: &SessionTerms) -> Result<CheckedTerms, TermsError> {
        Self::check_release(terms)?;
        let packages = self.packages;
        if terms.mode != packages.fingerprint() {
            return Err(TermsError::OtherMode);
        }
        if terms.map != *packages.map_name() {
            return Err(TermsError::OtherMap);
        }
        if !terms
            .dependencies
            .iter()
            .copied()
            .eq(packages.dependency_fingerprints())
        {
            return Err(TermsError::OtherDependencies);
        }
        let player_slots =
            u64::try_from(terms.player_slots.len()).expect("a player slot count fits u64");
        let most = packages.manifest().most_players();
        if player_slots == 0 || player_slots > most {
            return Err(TermsError::PlayerSlots { player_slots, most });
        }
        self.runs_at(terms.tick_hz)?;
        let least = Release::LEAST_PAYLOAD_LEN;
        let max = terms.inputs.max_payload_len;
        if max < least {
            return Err(TermsError::PayloadTooSmall { max, least });
        }
        let visibility = Visibility::decode(&terms.visibility).map_err(TermsError::Visibility)?;
        if !self.visibility().admits(&visibility) {
            return Err(TermsError::OtherVisibility);
        }
        let options =
            OptionPicks::checked(self.options(), &terms.options).map_err(HostPickError::from)?;
        let player_slots = PlayerSlotPicks::checked(
            self.choices(),
            terms.player_slots.len(),
            &terms.player_slot_picks,
        )
        .map_err(HostPickError::from)?;
        let teams = SlotTeams::checked(
            &packages.manifest().teams,
            terms.player_slots.len(),
            &terms.teams,
        )
        .map_err(HostPickError::from)?;
        let picks = HostPicks {
            options,
            player_slots,
            teams,
        };
        if let Some(map) = self.map_players(PlayerSlotPlan::Player) {
            let person = |plan: &PlayerSlotPlan| match plan {
                PlayerSlotPlan::Open => PlayerSlotPlan::Player,
                plan => *plan,
            };
            let plans = terms.player_slots.iter().map(person);
            let held = plans.eq(map.plans.iter().copied());
            let fixed =
                picks.player_slots == map.picks.player_slots && picks.teams == map.picks.teams;
            if !(held && fixed) {
                return Err(TermsError::OtherPlayers);
            }
        }
        Ok(CheckedTerms { visibility, picks })
    }

    /// An error when the mode does not run at `tick_hz`.
    pub fn runs_at(&self, tick_hz: NonZeroU32) -> Result<(), TermsError> {
        if !self.packages.manifest().tick_hz.contains(tick_hz) {
            return Err(TermsError::TickRate(tick_hz));
        }
        Ok(())
    }

    /// An error for `terms` of another engine release than this one, which a verifier checks
    /// before it reads the packages, as another release's packages need not read in this one.
    pub fn check_release(terms: &SessionTerms) -> Result<(), TermsError> {
        if terms.release != Version::ENGINE {
            return Err(TermsError::OtherRelease(terms.release));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
