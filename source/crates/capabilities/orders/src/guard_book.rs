use bevy_ecs::resource::Resource;
use campfire_common::Ticks;
use campfire_declarations::{Book, BookAt, BookCx, BookError, BookPlace, Section};
use campfire_math::{Distance, Num, Rounding};
use campfire_values::TimeTooLarge;

use crate::error::GuardError;
use crate::mode_guard_data::ModeGuardData;

/// The mode's `[guard]` as a match runs it, none for a mode of none, which refuses a guard
/// (04-capabilities/control.md, The mode's `[guard]` gives its numbers). Package data, not state.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
#[component(immutable)]
pub struct GuardBook(pub(crate) Option<GuardRule>);

/// How a guard runs: its inner and outer ranges as ratios of its unit's sight, the outer at
/// least the inner, the ticks it chases a target out of the inner range, and its scans' periods
/// at its point and on its way back, each at least a tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct GuardRule {
    pub(crate) inner: Num,
    pub(crate) outer: Num,
    pub(crate) chase: Ticks,
    pub(crate) scan: Ticks,
    pub(crate) return_scan: Ticks,
}

impl GuardRule {
    /// How a guard of a unit of `sight` runs: its ranges the rule's ratios of its sight, each
    /// rounded down, and the rule's times.
    pub(crate) fn run(self, sight: Num) -> GuardRun {
        let of = |ratio: Num| {
            let range = sight.saturating_mul(ratio, Rounding::Floor);
            Distance::new(range).expect("a sight and a ratio of at least 0")
        };
        GuardRun {
            inner: of(self.inner),
            outer: of(self.outer),
            chase: self.chase,
            scan: self.scan,
            return_scan: self.return_scan,
        }
    }
}

/// How one guard runs: its inner and outer ranges round its post, the outer at least the inner,
/// the ticks it chases a target out of the inner range, and its scans' periods at its point and
/// on its way back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct GuardRun {
    pub(crate) inner: Distance,
    pub(crate) outer: Distance,
    pub(crate) chase: Ticks,
    pub(crate) scan: Ticks,
    pub(crate) return_scan: Ticks,
}

impl Book for GuardBook {
    const SCRIPTS_ONLY: bool = false;
}

impl GuardBook {
    /// The inner range of a guard of a unit of `sight`, its rule's ratio of it, which a client
    /// shows about the point a player aims a guard at; none for a mode of no guard.
    pub fn inner_range(&self, sight: Num) -> Option<Distance> {
        Some(self.0?.run(sight).inner)
    }

    /// The mode's `[guard]`; an error for a negative ratio, an outer one below the inner, or a
    /// time too long to count.
    pub fn build(cx: &BookCx<'_>) -> Result<Self, BookError> {
        let Some(data) = cx.mode_section::<ModeGuardData>() else {
            return Ok(Self(None));
        };
        let rule = |error| BookAt::mode(BookPlace::Section(ModeGuardData::KEY)).rule(error);
        if data.inner < Num::ZERO {
            return Err(rule(GuardError::Negative));
        }
        if data.outer < data.inner {
            return Err(rule(GuardError::OuterInside));
        }
        let time = |ms| {
            cx.rate()
                .duration(ms)
                .ok_or_else(|| rule(GuardError::Time(TimeTooLarge)))
        };
        Ok(Self(Some(GuardRule {
            inner: data.inner,
            outer: data.outer,
            chase: time(data.chase_ms)?,
            scan: time(data.scan_ms)?,
            return_scan: time(data.return_scan_ms)?,
        })))
    }
}

#[cfg(test)]
mod tests {
    use campfire_common::Ticks;
    use campfire_math::{Distance, Num};

    use crate::guard_book::{GuardBook, GuardRule};

    #[test]
    fn a_guard_s_inner_range_is_its_ratio_of_the_sight_rounded_down() {
        // A ratio of 1.5 of a sight of 100 is 150; of a sight of one step past 3, 4.5 and a step
        // and a half, rounded down to 4.5 and a step. A mode of no guard gives none.
        let tick = Ticks::new(1);
        let book = GuardBook(Some(GuardRule {
            inner: Num::int(3) / 2,
            outer: Num::int(2),
            chase: tick,
            scan: tick,
            return_scan: tick,
        }));
        let range = |sight| book.inner_range(sight).map(Distance::get);
        assert_eq!(range(Num::int(100)), Some(Num::int(150)));
        let sight = Num::int(3) + Num::EPSILON;
        assert_eq!(range(sight), Some(Num::int(9) / 2 + Num::EPSILON));
        assert_eq!(GuardBook(None).inner_range(Num::int(100)), None);
    }
}
