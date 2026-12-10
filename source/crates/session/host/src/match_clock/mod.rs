use campfire_common::{Tick, Ticks};
use campfire_net_core::NetTick;
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};
use thiserror::Error;

/// Maps the stack's ticks to sim ticks: sim tick `first` is the stack's tick `start`, the tick
/// the match started in, or ran on in after a restore, so the ticks a crash lost take no time in
/// the sim. Its `first` leaves room for every tick the stack counts, so no sim tick it gives
/// passes `Tick::LIMIT`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct MatchClock {
    start: NetTick,
    first: Tick,
}

/// A clock's first sim tick leaves no room for the stack's ticks under the latest a match makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("a clock whose ticks pass the latest a match makes")]
pub struct MatchClockRange;

impl MatchClock {
    /// The latest `first` of a clock: 2³² ticks before `Tick::LIMIT`, the stack's ticks and the
    /// one after its last.
    const FIRST_MAX: u64 = Tick::LIMIT.get() - (1 << 32);

    /// The clock of a match that runs sim tick `first` in `start`; an error for a `first` past
    /// the latest that leaves the stack's ticks room, which no match reaches.
    pub const fn new(start: NetTick, first: Tick) -> Result<Self, MatchClockRange> {
        if first.get() > Self::FIRST_MAX {
            return Err(MatchClockRange);
        }
        Ok(Self { start, first })
    }

    /// The clock of a match whose next sim tick, `next`, runs in the stack's tick after `now`,
    /// the local timeline's: a match that begins, restores or loads in this frame.
    pub fn rebase(now: NetTick, next: Tick) -> Self {
        Self::new(now + 1, next).expect("a match's ticks stay under the latest it makes")
    }

    /// The same clock from sim tick `first` on, at or after its own first: what a client that
    /// joins the match there runs by, as it holds no sim tick before.
    #[must_use]
    pub fn since(self, first: Tick) -> Self {
        Self::new(self.net_tick(first), first)
            .expect("a match's ticks stay under the latest it makes")
    }

    /// The stack's tick that is sim tick `first`.
    pub const fn start(self) -> NetTick {
        self.start
    }

    pub const fn first(self) -> Tick {
        self.first
    }

    /// The stack's tick of the sim tick `tick`, at or after `first`.
    pub fn net_tick(self, tick: Tick) -> NetTick {
        let since = tick
            .since(self.first)
            .expect("a tick at or after the clock's first");
        let since = u32::try_from(since.get()).expect("a match's ticks fit the stack's");
        NetTick::new(
            self.start
                .get()
                .checked_add(since)
                .expect("a match's ticks fit the stack's"),
        )
    }

    /// The sim tick that runs after the stack's tick `tick`: the one the state the server sent
    /// in `tick` stands before, as a server sends its update after its tick runs; the clock's
    /// first before it starts.
    pub fn next_after(self, tick: NetTick) -> Tick {
        self.sim_tick(tick)
            .map_or(self.first, |ran| ran.after(Ticks::ONE))
    }

    /// The sim tick of `tick`; `None` before the match starts, or runs on.
    pub fn sim_tick(self, tick: NetTick) -> Option<Tick> {
        let since = tick.get().checked_sub(self.start.get())?;
        Some(self.first.after(Ticks::new(u64::from(since))))
    }
}

/// A match start is untrusted, so a clock whose ticks pass the latest a match makes fails to
/// decode, and no client runs by one.
impl<'de> Deserialize<'de> for MatchClock {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(rename = "MatchClock")]
        struct Unchecked {
            start: NetTick,
            first: Tick,
        }
        let Unchecked { start, first } = Unchecked::deserialize(deserializer)?;
        Self::new(start, first).map_err(D::Error::custom)
    }
}

#[cfg(test)]
mod tests;
