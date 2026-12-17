use std::time::Duration;

use bevy::ecs::entity::Entity;
use bevy::ecs::resource::Resource;

use crate::view::effects::effect_book::SoundId;
use crate::view::sounds::sound_play::PlayStop;

/// The plays their holders hold (eva-and-sound.md, A loop is held), at most one of each sound of
/// a holder, as `FiringTracker` keeps one handle of its loop.
#[derive(Resource, Debug, Default)]
pub(super) struct HeldPlays(Vec<HeldPlay>);

/// A play a holder holds: the holder, its sound, its entity and its stop, and the time of the
/// view's clock until which the holder holds it.
#[derive(Debug, Clone)]
pub(super) struct HeldPlay {
    pub(super) holder: Entity,
    pub(super) sound: SoundId,
    pub(super) play: Entity,
    pub(super) stop: PlayStop,
    pub(super) until: Duration,
}

impl HeldPlays {
    /// Holds the play of `sound` its holder `holder` holds until `until`, if later than it held it;
    /// whether one plays.
    pub(super) fn renew(&mut self, holder: Entity, sound: SoundId, until: Duration) -> bool {
        let held = self
            .0
            .iter_mut()
            .find(|held| held.holder == holder && held.sound == sound);
        held.map(|held| held.until = held.until.max(until))
            .is_some()
    }

    /// Holds `held`, of a holder that holds no play of its sound.
    pub(super) fn add(&mut self, held: HeldPlay) {
        debug_assert!(
            !self
                .0
                .iter()
                .any(|other| other.holder == held.holder && other.sound == held.sound),
            "one play of a sound a holder holds"
        );
        self.0.push(held);
    }

    /// Releases each play at `now`: forgets one that is gone, by `plays`; cuts one whose holder
    /// is gone, by `held_by`, with `cut`, as a play that loses its object's place is cut; and
    /// stops one past its time, its file and its decay still to play.
    pub(super) fn release(
        &mut self,
        now: Duration,
        plays: impl Fn(Entity) -> bool,
        held_by: impl Fn(Entity) -> bool,
        mut cut: impl FnMut(Entity),
    ) {
        self.0.retain(|held| {
            if !plays(held.play) {
                false
            } else if !held_by(held.holder) {
                cut(held.play);
                false
            } else if now > held.until {
                held.stop.stop();
                false
            } else {
                true
            }
        });
    }
}

#[cfg(test)]
pub(super) mod reach_in {
    use super::*;

    impl HeldPlays {
        /// The plays held, in the order they were held.
        pub(in crate::view::sounds) fn plays(&self) -> Vec<Entity> {
            self.0.iter().map(|held| held.play).collect()
        }
    }
}
