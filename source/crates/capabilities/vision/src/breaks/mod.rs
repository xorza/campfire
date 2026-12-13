use campfire_actions::{ActionProgress, InProgress, OrderPhase};

use crate::stealth_data::StealthBreak;

/// A set of a stealth's breaks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Breaks(u8);

impl Breaks {
    pub const fn holds(self, of: StealthBreak) -> bool {
        self.0 & Self::bit(of) != 0
    }

    /// Whether it holds a break of `other`.
    pub const fn meets(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }

    /// It with `of` when `on`.
    #[must_use]
    pub const fn with(self, of: StealthBreak, on: bool) -> Self {
        if on {
            Self(self.0 | Self::bit(of))
        } else {
            self
        }
    }

    /// The breaks a unit's `progress` holds: `attack` while its attacks aim at a target, as Zero
    /// Hour's `IS_FIRING_WEAPON` holds from the approach on, and `cast` while a cast it was
    /// ordered started, charges or channels, as its `IS_USING_ABILITY` holds from the
    /// preparation on (04-capabilities/vision.md, The breaks).
    pub fn of_progress(progress: &ActionProgress) -> Self {
        let casts = matches!(
            progress.in_progress(),
            Some(
                InProgress::Order {
                    phase: OrderPhase::Started(_),
                    ..
                } | InProgress::Charge { .. }
                    | InProgress::Channel { .. }
            )
        );
        Self::default()
            .with(StealthBreak::Attack, progress.aimed_at().is_some())
            .with(StealthBreak::Cast, casts)
    }

    const fn bit(of: StealthBreak) -> u8 {
        1 << of as u8
    }
}

impl FromIterator<StealthBreak> for Breaks {
    fn from_iter<I: IntoIterator<Item = StealthBreak>>(breaks: I) -> Self {
        Self(breaks.into_iter().fold(0, |set, of| set | Self::bit(of)))
    }
}

impl<const N: usize> From<[StealthBreak; N]> for Breaks {
    fn from(breaks: [StealthBreak; N]) -> Self {
        breaks.into_iter().collect()
    }
}

#[cfg(test)]
mod tests;
