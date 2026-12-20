use bevy_ecs::change_detection::Mut;
use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_common::{EnumIdents, NamedEnum, Tick, Ticks};
use campfire_math::{Num, Vec3};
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
use crate::recent_log::RecentLog;

/// The cues the mode's scripts gave, on the match's entity from its spawn, which every client
/// receives as they change and plays each new one of once (03-game-scripting.md, A cue plays once).
/// Its log holds the cues of a few ticks of a mode's busiest scripts.
#[derive(Component, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchCues(RecentLog<Cue, 32>);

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
    Mark {
        mark: MinimapMark,
        at: Vec3,
    },
    /// A shake of the view of `strength` world units, at a place, or wherever each player looks.
    Shake {
        strength: Num,
        at: Option<Vec3>,
    },
    Tremor(CueTremor),
}

/// A turning of the view to and fro by up to `degrees`, less the further the camera stands from
/// `at`, none from `radius` on, dying away over `lasts`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CueTremor {
    pub at: Vec3,
    pub radius: Num,
    pub degrees: Num,
    pub lasts: Ticks,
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
    /// The cues of the match of `world`.
    pub(crate) fn of_match(world: &mut World) -> Mut<'_, Self> {
        let entity = world.match_entity();
        let entity = entity.expect("a match that started has its entity");
        let cues = world.get_mut::<Self>(entity);
        cues.expect("a match holds its cues from its spawn")
    }

    /// Gives `cue` at `tick`.
    pub(crate) fn give(&mut self, cue: Cue, tick: Tick) {
        self.0.give(cue, tick);
    }

    pub const fn log(&self) -> &RecentLog<Cue, 32> {
        &self.0
    }
}

impl SimComponent for MatchCues {
    const NAME: &'static str = "mode.cues";
    type Host = MatchEntity;

    // Each cue of a sound of the mode's and of a place within the world's bound, and each shake of
    // a strength.
    fn check(&self, world: &World, _: Entity) -> bool {
        let sounds = world.resource::<MatchNames>().count::<ModeSoundId>();
        self.0.holds(|cue| match cue {
            Cue::Sound { sound, at } => sound.index() < sounds && at.is_none_or(Vec3::within_bound),
            Cue::Speech(sound) | Cue::StopSound(sound) => sound.index() < sounds,
            Cue::StopSilenced => true,
            Cue::Mark { at, .. } => at.within_bound(),
            Cue::Shake { strength, at } => {
                *strength > Num::ZERO && at.is_none_or(Vec3::within_bound)
            }
            Cue::Tremor(tremor) => {
                tremor.at.within_bound()
                    && tremor.radius > Num::ZERO
                    && tremor.degrees > Num::ZERO
                    && tremor.lasts > Ticks::ZERO
            }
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
