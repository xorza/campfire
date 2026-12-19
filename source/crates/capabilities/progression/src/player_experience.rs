use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_math::Num;
use campfire_players::Player;
use campfire_sim::SimComponent;
use campfire_states::{Replication, SentOnChange};
use campfire_stats::Level;
use campfire_values::TrackId;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::experience::{Experience, TrackRaise};
use crate::tracks::track_book::TrackBook;
use crate::tracks::track_data::TrackThresholds;
use crate::tracks::track_set::TrackSet;

/// A player's experience and level on each of the mode's player tracks, as a unit's `Experience`
/// holds a unit's (04-capabilities/progression.md, A track of players), and the level each track
/// the mode capped gives it at most, by track (04-capabilities/progression.md, A player's level
/// may be capped). State, sent to its owner.
#[derive(Component, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerExperience {
    experience: Experience,
    caps: Vec<LevelCap>,
}

/// The most a track gives its player: the experience `level` needs, and no more.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct LevelCap {
    track: TrackId,
    level: Level,
}

impl PlayerExperience {
    /// No experience on each of `tracks`, none capped.
    pub(crate) fn new(tracks: TrackSet) -> Self {
        Self {
            experience: Experience::new(tracks),
            caps: Vec::new(),
        }
    }

    pub const fn get(&self) -> &Experience {
        &self.experience
    }

    /// Caps `track` at `level`, one it has, in place of its cap before; what it holds past it
    /// stays.
    pub(crate) fn cap(&mut self, track: TrackId, level: Level) {
        let cap = LevelCap { track, level };
        match self.caps.binary_search_by_key(&track, |cap| cap.track) {
            Ok(at) => self.caps[at] = cap,
            Err(at) => self.caps.insert(at, cap),
        }
    }

    /// Adds `amount`, not negative, to `track`, which it has, of `thresholds`, up to what its cap
    /// needs.
    pub(crate) fn add(
        &mut self,
        track: TrackId,
        amount: Num,
        thresholds: TrackThresholds<'_>,
    ) -> TrackRaise {
        let cap = self.caps.iter().find(|cap| cap.track == track);
        let amount = cap.map_or(amount, |cap| {
            let held = self.experience.get(track).map_or(Num::ZERO, |held| held.xp);
            let most = thresholds.of_level(cap.level).unwrap_or(Num::ZERO);
            amount.min((most - held).max(Num::ZERO))
        });
        self.experience.add(track, amount, thresholds)
    }
}

impl SimComponent for PlayerExperience {
    const NAME: &'static str = "progression.player_experience";
    type Host = Player;

    // Its tracks are exactly the mode's player tracks, each at a level the track has: a grant
    // to a player reads the track it names, which is any of them. Its caps are of them, each
    // once, in order, as a cap is found by its track, at a level the track has.
    fn check(&self, world: &World, _: Entity) -> bool {
        let book = world.resource::<TrackBook>();
        let tracks = self.experience.iter().map(|held| held.track);
        let caps = &self.caps;
        self.experience.fits(book)
            && tracks.eq(book.player_tracks().iter())
            && caps.is_sorted_by(|a, b| a.track < b.track)
            && caps.iter().all(|cap| {
                self.experience.get(cap.track).is_some() && cap.level <= book.last_level(cap.track)
            })
    }
}

impl Replication for PlayerExperience {
    const KIND: DataKind = DataKind::Progression;
    type Sending = SentOnChange;
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use super::*;

    impl PlayerExperience {
        /// `experience`, none of its tracks capped.
        pub const fn holding(experience: Experience) -> Self {
            Self {
                experience,
                caps: Vec::new(),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_capped_track_stops_at_its_levels_experience_and_never_falls() {
        // The sample's track 1 has level 2 at 50; track 0 levels 2 and 3 at 100 and 300.
        let book = TrackBook::sample();
        let [level, valor] = [0, 1].map(TrackId::new);
        let mut held = PlayerExperience::new(TrackSet::from([level, valor]));
        let at = |held: &PlayerExperience, track| {
            let held = held.get().get(track).unwrap();
            (held.xp, held.level.get())
        };
        let cap = |level| Level::new(level).unwrap();
        // At a cap of 2, 70 and 250 more come to 100, what level 2 needs, and the other track
        // takes all of its own.
        held.cap(level, cap(2));
        held.add(level, Num::int(70), book.thresholds(level));
        assert_eq!(at(&held, level), (Num::int(70), 1));
        let raised = held.add(level, Num::int(250), book.thresholds(level));
        assert_eq!((raised.from.get(), raised.to.get()), (1, 2));
        assert_eq!(at(&held, level), (Num::int(100), 2));
        held.add(valor, Num::int(60), book.thresholds(valor));
        assert_eq!(at(&held, valor), (Num::int(60), 2));
        // A cap of 1, which needs nothing, adds none and takes none; one of 3 lets it on.
        held.cap(level, cap(1));
        held.add(level, Num::int(500), book.thresholds(level));
        assert_eq!(at(&held, level), (Num::int(100), 2));
        held.cap(level, cap(3));
        held.add(level, Num::int(500), book.thresholds(level));
        assert_eq!(at(&held, level), (Num::int(300), 3));
    }
}
