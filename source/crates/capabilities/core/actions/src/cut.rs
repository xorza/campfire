use campfire_common::{Tick, Ticks};
use campfire_math::{Num, Rounding};

/// How much a cut takes off a time: a span, or a share from 0 to 1 of what is left, what stays
/// rounding up to a whole tick, as every time does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cut {
    By(Ticks),
    Share(Num),
}

impl Cut {
    /// The tick a wait to `at` ends once cut at `now`, no earlier than `now`
    /// (04-capabilities/actions.md, A cut never ends a wait early).
    pub(crate) fn of(self, at: Tick, now: Tick) -> Tick {
        let left = at.since(now).unwrap_or(Ticks::ZERO).get();
        let kept = match self {
            Self::By(cut) => left.saturating_sub(cut.get()),
            Self::Share(share) => {
                debug_assert!((Num::ZERO..=Num::ONE).contains(&share));
                (Num::ONE - share)
                    .scale_count(left, Rounding::Ceiling)
                    .expect("a share of 0 to 1 of a time is a time")
            }
        };
        now.after(Ticks::new(kept))
    }
}
