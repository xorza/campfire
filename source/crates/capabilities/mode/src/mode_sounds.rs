use std::collections::VecDeque;

use bevy_ecs::change_detection::Mut;
use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_math::Num;
use campfire_names::MatchNames;
use campfire_players::MatchEntity;
use campfire_sim::SimComponent;
use campfire_states::{Replication, SentOnChange};
use campfire_units::UnitsWorld;
use campfire_values::NameId;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::mode_sound_id::ModeSoundId;

/// The plays of the mode's sounds and their volumes, on the match's entity, which every client
/// receives as they change and plays each new play of flat (03-game-scripting.md, A mode's sounds
/// are its declared ones): how many plays the match made, its last plays, and each sound's volume
/// in place of its event's. It comes with the spawn of the match of a mode of sounds, so a client
/// that joins late plays none it missed.
#[derive(Component, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModeSounds {
    played: u64,
    /// The latest last, at most `RECENT`.
    recent: VecDeque<ModeSoundId>,
    /// By sound, none for its event's own.
    volumes: Box<[Option<Num>]>,
}

impl ModeSounds {
    /// The most plays it holds, which a client that receives it seldom hears the last of: the
    /// plays of a few ticks of a mode's busiest scripts.
    pub const RECENT: usize = 16;

    /// The sounds of a mode of `sounds` sounds, none played, each at its event's volume.
    pub(crate) fn new(sounds: usize) -> Self {
        Self {
            played: 0,
            recent: VecDeque::with_capacity(Self::RECENT),
            volumes: vec![None; sounds].into_boxed_slice(),
        }
    }

    /// The sounds of a match of the mode's `sounds` sounds as it spawns, none for a mode of none.
    pub(crate) fn spawned(sounds: usize) -> Option<Self> {
        (sounds > 0).then(|| Self::new(sounds))
    }

    /// The sounds of the match of `world`, whose mode declares a sound.
    pub(crate) fn of_match(world: &mut World) -> Mut<'_, Self> {
        let entity = world.match_entity();
        let entity = entity.expect("a match that started has its entity");
        let sounds = world.get_mut::<Self>(entity);
        sounds.expect("the match of a mode of sounds holds them from its spawn")
    }

    /// Holds a play of `sound` as the latest, the oldest it holds going past `RECENT`.
    pub(crate) fn play(&mut self, sound: ModeSoundId) {
        assert!(sound.index() < self.volumes.len(), "a sound of the mode's");
        if self.recent.len() == Self::RECENT {
            self.recent.pop_front();
        }
        self.recent.push_back(sound);
        self.played += 1;
    }

    /// Sets the volume of each play of `sound` to `volume`, 0 or more, in place of its event's.
    pub(crate) fn set_volume(&mut self, sound: ModeSoundId, volume: Num) {
        assert!(volume >= Num::ZERO, "a volume is 0 or more");
        self.volumes[sound.index()] = Some(volume);
    }

    /// How many plays the match made.
    pub const fn played(&self) -> u64 {
        self.played
    }

    /// The plays the match made after its first `heard`, the oldest first: those it still holds,
    /// none for `heard` at its count or past it.
    pub fn since(&self, heard: u64) -> impl ExactSizeIterator<Item = ModeSoundId> + '_ {
        let new = self.played.saturating_sub(heard);
        let held = usize::try_from(new).map_or(self.recent.len(), |new| new.min(self.recent.len()));
        self.recent.range(self.recent.len() - held..).copied()
    }

    /// Each sound's volume in place of its event's, by sound, none for its event's own.
    pub fn volumes(&self) -> &[Option<Num>] {
        &self.volumes
    }
}

impl SimComponent for ModeSounds {
    const NAME: &'static str = "mode.sounds";
    type Host = MatchEntity;

    // A volume of each of the mode's sounds, each 0 or more, and no more plays held than made, nor
    // than `RECENT`, each of a sound of the mode's.
    fn check(&self, world: &World, _: Entity) -> bool {
        let sounds = world.resource::<MatchNames>().count::<ModeSoundId>();
        self.volumes.len() == sounds
            && self
                .volumes
                .iter()
                .flatten()
                .all(|&volume| volume >= Num::ZERO)
            && self.recent.len() <= Self::RECENT
            && u64::try_from(self.recent.len()).is_ok_and(|held| held <= self.played)
            && self.recent.iter().all(|sound| sound.index() < sounds)
    }
}

impl Replication for ModeSounds {
    const KIND: DataKind = DataKind::Match;
    type Sending = SentOnChange;
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use super::*;

    impl ModeSounds {
        /// The sounds of a mode of `sounds` sounds as its match spawns, as a test of what reads
        /// them makes them.
        pub fn of_mode(sounds: usize) -> Self {
            Self::new(sounds)
        }

        /// Holds a play of `sound`, as a test of what reads the plays makes one.
        pub fn hold_play(&mut self, sound: ModeSoundId) {
            self.play(sound);
        }

        /// Sets `sound`'s volume, as a test of what reads the volumes sets one.
        pub fn hold_volume(&mut self, sound: ModeSoundId, volume: Num) {
            self.set_volume(sound, volume);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_client_hears_the_plays_past_its_count_that_the_sounds_still_hold() {
        let [a, b] = [0, 1].map(ModeSoundId::at);
        assert_eq!(ModeSounds::spawned(0), None);
        let mut sounds = ModeSounds::spawned(2).unwrap();
        assert_eq!(sounds.since(0).len(), 0);
        sounds.play(a);
        sounds.play(b);
        sounds.play(a);
        // Of 3 plays, a client that heard 1 hears the 2 after it, the oldest first; one that heard
        // all 3, or more, as a count it holds of an earlier match never is, hears none.
        assert_eq!(sounds.played(), 3);
        assert_eq!(sounds.since(1).collect::<Vec<_>>(), [b, a]);
        assert_eq!(sounds.since(0).collect::<Vec<_>>(), [a, b, a]);
        assert_eq!(sounds.since(3).len(), 0);
        assert_eq!(sounds.since(4).len(), 0);
        // 20 plays more, 23 in all: the last 16 alone are held, the first 7 gone, so a client
        // that heard 1 hears the 16 it can.
        for _ in 0..20 {
            sounds.play(b);
        }
        assert_eq!(sounds.played(), 23);
        assert_eq!(sounds.since(1).len(), ModeSounds::RECENT);
        assert_eq!(sounds.since(20).collect::<Vec<_>>(), [b, b, b]);
    }

    #[test]
    fn a_volume_holds_in_place_of_its_events_for_its_sound_alone() {
        let mut sounds = ModeSounds::new(3);
        sounds.set_volume(ModeSoundId::at(1), Num::int(2));
        assert_eq!(sounds.volumes(), [None, Some(Num::int(2)), None]);
        sounds.set_volume(ModeSoundId::at(1), Num::ZERO);
        assert_eq!(sounds.volumes(), [None, Some(Num::ZERO), None]);
    }
}
