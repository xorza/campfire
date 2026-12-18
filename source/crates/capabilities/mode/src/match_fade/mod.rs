use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_common::{EnumIdents, NamedEnum, Tick};
use campfire_math::{Num, Rounding};
use campfire_players::MatchEntity;
use campfire_script::enum_script_arg;
use campfire_sim::SimComponent;
use campfire_states::{Replication, SentOnChange};
use campfire_values::{EngineEnum, ScriptEnum};
use campfire_visibility::DataKind;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// The match's one fade over every player's view, on the match's entity, which a fade the mode sets
/// replaces (03-game-scripting.md, A fade is the match's): a gray of a level drawn over the world
/// by its blend, which rises from `from` to `to` over `rise` ticks, holds `to` for `hold`, and
/// falls back over `fall`, from the tick it began in. It comes with the mode's first fade, so a
/// match of none holds none.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchFade {
    pub blend: FadeBlend,
    pub from: Num,
    pub to: Num,
    pub rise: u32,
    pub hold: u32,
    pub fall: u32,
    pub start: Tick,
}

/// How a fade's gray mixes with the world under it: added, subtracted, multiplied, or multiplied
/// by twice the world, twice, which saturates its colors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, EnumIdents, NamedEnum)]
pub enum FadeBlend {
    Add,
    Subtract,
    Multiply,
    Saturate,
}

impl MatchFade {
    /// Its level in `tick`, from 0 to 1 as its ends are: as `ScriptEngine::updateFades` steps it a
    /// frame each tick from its start, the first tick of a fade of no rise one step on, as
    /// `setFade` steps one at once; `from` then up its rise, `to` through its hold, then back down
    /// its fall, short of `from` by a step, as its last step divides by one more than its ticks;
    /// none before its start, and past its fall.
    pub fn level(&self, tick: Tick) -> Option<Num> {
        let since = tick.get().checked_sub(self.start.get())?;
        let mut step = since.checked_add(u64::from(self.rise == 0))?;
        let (rise, hold, fall) = (self.rise.into(), self.hold.into(), self.fall.into());
        if step <= rise {
            return Some(Self::between(self.from, self.to, step, rise));
        }
        step -= rise;
        if step <= hold {
            return Some(self.to);
        }
        step -= hold;
        (step <= fall).then(|| Self::between(self.to, self.from, step, fall + 1))
    }

    /// `a` moved `step` of `steps` of the way to `b`, `steps` above 0 and `step` at most them.
    fn between(a: Num, b: Num, step: u64, steps: u64) -> Num {
        let span = b
            .checked_sub(a)
            .expect("levels from 0 to 1 differ by at most 1");
        let [step, steps] =
            [step, steps].map(|count| i64::try_from(count).expect("a phase fits u32"));
        let moved = span.checked_mul_div_int(step, steps, Rounding::NearestEven);
        a.checked_add(moved.expect("a share of at most 1 of a span of at most 1"))
            .expect("a level between two levels")
    }
}

impl SimComponent for MatchFade {
    const NAME: &'static str = "mode.fade";
    type Host = MatchEntity;

    // Its levels from 0 to 1.
    fn check(&self, _: &World, _: Entity) -> bool {
        [self.from, self.to]
            .iter()
            .all(|level| (Num::ZERO..=Num::ONE).contains(level))
    }
}

impl Replication for MatchFade {
    const KIND: DataKind = DataKind::Match;
    type Sending = SentOnChange;
}

/// Written and read as serde's derive does a unit variant: a binary format, as a snapshot, by its
/// place, and a text format, as data, by its name.
impl Serialize for FadeBlend {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.serialize_member(serializer)
    }
}

impl<'de> Deserialize<'de> for FadeBlend {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::deserialize_member(deserializer)
    }
}

/// `FadeBlend::Add` and the others in scripts.
impl ScriptEnum for FadeBlend {
    const ENUM: EngineEnum = EngineEnum::new("FadeBlend");
    const SCRIPT_NAMES: &'static [&'static str] = &Self::IDENTS;
}

enum_script_arg!(FadeBlend);

#[cfg(test)]
mod tests;
