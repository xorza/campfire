use std::num::NonZeroUsize;

use campfire_common::Ticks;
use campfire_math::Num;
use campfire_script::{Frame, ScriptCall};
use campfire_sim::MatchRate;
use campfire_values::{Number, UnknownName};

use crate::effect_names::EffectNames;

/// A number of a listed effect: a value, or the param at its place among its action's, which the
/// frame holds at the call's rank.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Amount {
    Value(Num),
    Param(usize),
}

impl Amount {
    /// `number`, which its effect list's book holds a sim number, its param resolved by
    /// `names`; an error for a param its action does not declare.
    pub fn of(number: &Number, names: EffectNames<'_>) -> Result<Self, UnknownName> {
        Ok(match number {
            Number::Value(value) => Self::Value(
                value
                    .to_num()
                    .expect("an effect list's book holds each number a sim number"),
            ),
            Number::Param(reference) => Self::Param(names.param_named(&reference.param)?),
        })
    }

    /// Its value in `frame`, a call of its action: 0 for a scaling param below zero, which its
    /// source's stats can make it, as the load checks every other number not negative.
    pub fn number(self, frame: &Frame) -> Num {
        match self {
            Self::Value(value) => value,
            Self::Param(at) => frame
                .param_at(at)
                .expect("an effect list's book holds each param it reads")
                .to_num()
                .expect("an effect list's book holds each param it reads a number")
                .max(Num::ZERO),
        }
    }

    /// Its value in `frame` as a duration in milliseconds, in ticks of `rate`: whole, as the load
    /// checks every duration, so its floor is exact.
    pub fn duration(self, frame: &Frame, rate: MatchRate) -> Ticks {
        let ms = self.number(frame).floor();
        let ms = u64::try_from(ms).expect("a duration's book holds it not negative");
        rate.duration(ms)
            .expect("a duration's book holds it within a u32 of milliseconds")
    }

    /// Its duration in `frame` at `rate`, or, with `most`, a draw of whole ticks from it to that
    /// duration, of the acting unit's sequence, as a spawn draws its life; a most below it draws
    /// it.
    pub fn drawn_duration(self, most: Option<Self>, frame: &mut Frame, rate: MatchRate) -> Ticks {
        let least = self.duration(frame, rate);
        let Some(most) = most else {
            return least;
        };
        let most = most.duration(frame, rate).max(least);
        let span = usize::try_from(most.get() - least.get() + 1)
            .ok()
            .and_then(NonZeroUsize::new)
            .expect("a u32 of milliseconds spans a usize of ticks, at least one");
        let drawn = frame
            .extension_mut::<ScriptCall>()
            .expect("every match with lists draws")
            .pick(span);
        Ticks::new(least.get() + u64::try_from(drawn).expect("a usize fits a u64"))
    }
}
