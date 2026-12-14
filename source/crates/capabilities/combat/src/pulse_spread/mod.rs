use std::num::NonZeroU16;

use campfire_common::{Tick, Ticks};

/// A pulse's spread as the match runs it: its count of shots and the ticks they part, the shot
/// `k` from 0 at its first shot and `⌊k × over / count⌋` ticks, as
/// `ParticleUplinkCannonUpdate::update` times its damage pulses over its beam's life, so the
/// count holds where the ticks do not part evenly (04-capabilities/combat.md, A pulse may spread
/// its shots).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PulseSpread {
    pub count: NonZeroU16,
    pub over: Ticks,
}

impl PulseSpread {
    /// The tick of its shot `shot`, counted from 0, of a pulse whose first shot is at `start`;
    /// none from its count on.
    pub(crate) fn at(self, start: Tick, shot: u16) -> Option<Tick> {
        let count = self.count.get();
        (shot < count).then(|| {
            let share = u128::from(shot) * u128::from(self.over.get()) / u128::from(count);
            let share = u64::try_from(share).expect("a share of a span is within it");
            start.after(Ticks::new(share))
        })
    }
}

#[cfg(test)]
mod tests;
