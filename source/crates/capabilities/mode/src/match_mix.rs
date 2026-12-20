use bevy_ecs::change_detection::Mut;
use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_common::{EnumIdents, NamedEnum};
use campfire_math::Num;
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

/// How every client mixes the match's sounds, on the match's entity, as the mode's scripts set it
/// (03-game-scripting.md, A mode's sounds are its declared ones): the volume of each sound they set
/// one of, in place of its event's, by sound; the volume each part of the mix plays at times its
/// own; and whether the announcer speaks. It comes with the first change, so a match of none holds
/// none.
#[derive(Component, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchMix {
    sounds: Vec<SoundVolume>,
    effects: Num,
    speech: Num,
    music: Num,
    announcer: bool,
}

/// The volume of a sound's plays, 0 or more, in place of its event's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SoundVolume {
    pub sound: ModeSoundId,
    pub volume: Num,
}

/// A part of the mix: the sounds that are no speech, the speech, or the music.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, EnumIdents, NamedEnum)]
pub enum MixPart {
    Effects,
    Speech,
    Music,
}

impl MatchMix {
    /// The mix of the match of `world`, the default's of a match that held none.
    pub(crate) fn of_match(world: &mut World) -> Mut<'_, Self> {
        let entity = world.match_entity();
        let entity = entity.expect("a match that started has its entity");
        if world.get::<Self>(entity).is_none() {
            world.entity_mut(entity).insert(Self::default());
        }
        let mix = world.get_mut::<Self>(entity);
        mix.expect("the mix was just given")
    }

    /// Sets the volume of each play of `sound` to `volume`, 0 or more, in place of its event's, or
    /// to its event's again for none.
    pub(crate) fn set_sound(&mut self, sound: ModeSoundId, volume: Option<Num>) {
        let found = self.sounds.binary_search_by_key(&sound, |held| held.sound);
        match (found, volume) {
            (Ok(at), Some(volume)) => self.sounds[at].volume = volume,
            (Ok(at), None) => {
                self.sounds.remove(at);
            }
            (Err(at), Some(volume)) => self.sounds.insert(at, SoundVolume { sound, volume }),
            (Err(_), None) => {}
        }
    }

    /// Sets the volume of each sound's plays to its event's again.
    pub(crate) fn reset_sounds(&mut self) {
        self.sounds.clear();
    }

    /// Sets the volume `part` plays at times its own to `volume`, 0 or more.
    pub(crate) const fn set_part(&mut self, part: MixPart, volume: Num) {
        match part {
            MixPart::Effects => self.effects = volume,
            MixPart::Speech => self.speech = volume,
            MixPart::Music => self.music = volume,
        }
    }

    pub(crate) const fn set_announcer(&mut self, speaks: bool) {
        self.announcer = speaks;
    }

    /// Each sound whose volume the scripts set, by sound, and its volume.
    pub fn sounds(&self) -> &[SoundVolume] {
        &self.sounds
    }

    /// The volume `part` plays at times its own.
    pub const fn part(&self, part: MixPart) -> Num {
        match part {
            MixPart::Effects => self.effects,
            MixPart::Speech => self.speech,
            MixPart::Music => self.music,
        }
    }

    /// Whether the announcer speaks.
    pub const fn announces(&self) -> bool {
        self.announcer
    }
}

/// Each sound at its event's volume, each part at its own, and the announcer speaking.
impl Default for MatchMix {
    fn default() -> Self {
        Self {
            sounds: Vec::new(),
            effects: Num::ONE,
            speech: Num::ONE,
            music: Num::ONE,
            announcer: true,
        }
    }
}

impl SimComponent for MatchMix {
    const NAME: &'static str = "mode.mix";
    type Host = MatchEntity;

    // Each sound once, in order, one of the mode's, and each volume 0 or more.
    fn check(&self, world: &World, _: Entity) -> bool {
        let sounds = world.resource::<MatchNames>().count::<ModeSoundId>();
        self.sounds.is_sorted_by(|a, b| a.sound < b.sound)
            && (self.sounds.iter())
                .all(|held| held.sound.index() < sounds && held.volume >= Num::ZERO)
            && [self.effects, self.speech, self.music]
                .iter()
                .all(|&volume| volume >= Num::ZERO)
    }
}

impl Replication for MatchMix {
    const KIND: DataKind = DataKind::Match;
    type Sending = SentOnChange;
}

/// `MixPart::Effects` and the others in scripts.
impl ScriptEnum for MixPart {
    const ENUM: EngineEnum = EngineEnum::new("MixPart");
    const SCRIPT_NAMES: &'static [&'static str] = &Self::IDENTS;
}

enum_script_arg!(MixPart);

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use super::*;

    impl MatchMix {
        /// It with `sound` at `volume`, as a test of what reads the mix sets one.
        #[must_use]
        pub fn with_sound(mut self, sound: ModeSoundId, volume: Num) -> Self {
            self.set_sound(sound, Some(volume));
            self
        }

        /// It with `part` at `volume`.
        #[must_use]
        pub const fn with_part(mut self, part: MixPart, volume: Num) -> Self {
            self.set_part(part, volume);
            self
        }

        /// It with its announcer speaking or not.
        #[must_use]
        pub const fn with_announcer(mut self, speaks: bool) -> Self {
            self.set_announcer(speaks);
            self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_volume_holds_for_its_sound_alone_until_it_is_set_again() {
        let sound = ModeSoundId::at;
        let held = |at, volume| SoundVolume {
            sound: sound(at),
            volume: Num::int(volume),
        };
        let mut mix = MatchMix::default();
        assert_eq!(mix.sounds(), []);
        // Kept by sound, whichever came first.
        mix.set_sound(sound(4), Some(Num::int(2)));
        mix.set_sound(sound(1), Some(Num::ZERO));
        assert_eq!(mix.sounds(), [held(1, 0), held(4, 2)]);
        mix.set_sound(sound(4), Some(Num::int(3)));
        assert_eq!(mix.sounds(), [held(1, 0), held(4, 3)]);
        // Its event's again; one at its event's already stays.
        mix.set_sound(sound(1), None);
        mix.set_sound(sound(2), None);
        assert_eq!(mix.sounds(), [held(4, 3)]);
        mix.reset_sounds();
        assert_eq!(mix, MatchMix::default());
    }

    #[test]
    fn a_part_is_set_apart_from_the_others() {
        let mut mix = MatchMix::default();
        mix.set_part(MixPart::Speech, Num::int(2));
        mix.set_part(MixPart::Music, Num::ZERO);
        let parts = [MixPart::Effects, MixPart::Speech, MixPart::Music].map(|part| mix.part(part));
        assert_eq!(parts, [Num::ONE, Num::int(2), Num::ZERO]);
        mix.set_part(MixPart::Effects, Num::int(3));
        assert_eq!(mix.part(MixPart::Effects), Num::int(3));
        assert!(mix.announces());
        mix.set_announcer(false);
        assert!(!mix.announces());
    }
}
