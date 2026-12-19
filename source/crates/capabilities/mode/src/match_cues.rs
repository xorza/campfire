use std::collections::VecDeque;

use bevy_ecs::change_detection::Mut;
use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_common::{EnumIdents, NamedEnum, Tick};
use campfire_math::Vec3;
use campfire_names::MatchNames;
use campfire_players::MatchEntity;
use campfire_script::enum_script_arg;
use campfire_sim::SimComponent;
use campfire_states::{Replication, SentOnChange};
use campfire_units::UnitsWorld;
use campfire_values::{EngineEnum, NameId, ScriptEnum};
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::mode_sound_id::ModeSoundId;

/// The cues the mode's scripts gave, on the match's entity from its spawn, which every client
/// receives as they change and plays each new one of once (03-game-scripting.md, A cue plays once):
/// how many the match gave, and its last ones, each with the tick it was given at.
#[derive(Component, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchCues {
    given: u64,
    /// The latest last, at most `RECENT`.
    recent: VecDeque<GivenCue>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct GivenCue {
    cue: Cue,
    tick: Tick,
}

/// What a cue plays for every player.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Cue {
    /// A play of a sound, at a place, or flat for none.
    Sound {
        sound: ModeSoundId,
        at: Option<Vec3>,
    },
    /// A play of a speech alone: the speech playing stops, and none other plays until it ends.
    Speech(ModeSoundId),
    /// The end of each play of a sound.
    StopSound(ModeSoundId),
    /// The end of each play of a sound the mode holds at a volume of 0.
    StopSilenced,
    /// A mark on the minimap.
    Mark { mark: MinimapMark, at: Vec3 },
}

/// A mark a script makes on the minimap: an attack's, or an information's, as a beacon that comes
/// makes.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, EnumIdents, NamedEnum,
)]
pub enum MinimapMark {
    Attack,
    Information,
}

impl MatchCues {
    /// The most cues it holds, which a client that receives it seldom plays the last of: the cues
    /// of a few ticks of a mode's busiest scripts.
    pub const RECENT: usize = 32;

    /// The cues of the match of `world`.
    pub(crate) fn of_match(world: &mut World) -> Mut<'_, Self> {
        let entity = world.match_entity();
        let entity = entity.expect("a match that started has its entity");
        let cues = world.get_mut::<Self>(entity);
        cues.expect("a match holds its cues from its spawn")
    }

    /// Holds `cue`, given at `tick`, as the latest, the oldest it holds going past `RECENT`.
    pub(crate) fn give(&mut self, cue: Cue, tick: Tick) {
        if self.recent.len() == Self::RECENT {
            self.recent.pop_front();
        }
        self.recent.push_back(GivenCue { cue, tick });
        self.given += 1;
    }

    /// How many cues the match gave.
    pub const fn given(&self) -> u64 {
        self.given
    }

    /// How many cues the match gave before `tick`, those it no longer holds among them.
    pub fn given_before(&self, tick: Tick) -> u64 {
        let later = self.recent.iter().rev();
        let later = later.take_while(|given| given.tick >= tick).count();
        self.given - u64::try_from(later).expect("as many as it holds at most")
    }

    /// The cues the match gave after its first `played`, the oldest first: those it still holds,
    /// none for `played` at its count or past it.
    pub fn since(&self, played: u64) -> impl ExactSizeIterator<Item = Cue> + '_ {
        let new = self.given.saturating_sub(played);
        let held = usize::try_from(new).map_or(self.recent.len(), |new| new.min(self.recent.len()));
        self.recent
            .range(self.recent.len() - held..)
            .map(|given| given.cue)
    }
}

impl SimComponent for MatchCues {
    const NAME: &'static str = "mode.cues";
    type Host = MatchEntity;

    // No more cues held than given, nor than `RECENT`, in the order of their ticks, each of a sound of the mode's and of a place
    // within the world's bound.
    fn check(&self, world: &World, _: Entity) -> bool {
        let sounds = world.resource::<MatchNames>().count::<ModeSoundId>();
        self.recent.len() <= Self::RECENT
            && self.recent.iter().is_sorted_by_key(|given| given.tick)
            && u64::try_from(self.recent.len()).is_ok_and(|held| held <= self.given)
            && self.recent.iter().all(|given| match &given.cue {
                Cue::Sound { sound, at } => {
                    sound.index() < sounds && at.is_none_or(Vec3::within_bound)
                }
                Cue::Speech(sound) | Cue::StopSound(sound) => sound.index() < sounds,
                Cue::StopSilenced => true,
                Cue::Mark { at, .. } => at.within_bound(),
            })
    }
}

impl Replication for MatchCues {
    const KIND: DataKind = DataKind::Match;
    type Sending = SentOnChange;
}

/// `MinimapMark::Attack` and the others in scripts.
impl ScriptEnum for MinimapMark {
    const ENUM: EngineEnum = EngineEnum::new("MinimapMark");
    const SCRIPT_NAMES: &'static [&'static str] = &Self::IDENTS;
}

enum_script_arg!(MinimapMark);

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use super::*;

    impl MatchCues {
        /// Gives `cue` at `tick`, as a test of what plays the cues gives one.
        pub fn hold(&mut self, cue: Cue, tick: Tick) {
            self.give(cue, tick);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_client_plays_the_cues_past_its_count_that_the_match_still_holds() {
        let [a, b] = [0, 1].map(|at| Cue::StopSound(ModeSoundId::at(at)));
        let mut cues = MatchCues::default();
        assert_eq!(cues.since(0).len(), 0);
        for (cue, tick) in [(a, 4), (b, 7), (a, 7)] {
            cues.give(cue, Tick::new(tick));
        }
        // Of 3 cues, a client that played 1 plays the 2 after it, the oldest first; one that
        // played all 3, or more, as a count it holds of an earlier match never is, plays none.
        assert_eq!(cues.given(), 3);
        assert_eq!(cues.since(1).collect::<Vec<_>>(), [b, a]);
        assert_eq!(cues.since(0).collect::<Vec<_>>(), [a, b, a]);
        assert_eq!(cues.since(3).len(), 0);
        assert_eq!(cues.since(4).len(), 0);
        // Before tick 4 it gave none, before 5 to 7 one, and before 8 all 3.
        let before = [4, 5, 7, 8].map(|tick| cues.given_before(Tick::new(tick)));
        assert_eq!(before, [0, 1, 1, 3]);
        // 40 more, 43 in all: the last 32 alone are held, the first 11 gone, so a client that
        // played 1 plays the 32 it can.
        for _ in 0..40 {
            cues.give(b, Tick::new(9));
        }
        assert_eq!(cues.given(), 43);
        assert_eq!(cues.since(1).len(), MatchCues::RECENT);
        assert_eq!(cues.given_before(Tick::new(9)), 11);
        assert_eq!(cues.since(40).collect::<Vec<_>>(), [b, b, b]);
    }
}
