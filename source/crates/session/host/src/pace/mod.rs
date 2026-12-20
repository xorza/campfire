use std::num::NonZeroU32;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering};

use campfire_common::EnumAll;
use campfire_console::GameSpeed;
use campfire_math::TickRate;

/// The pause and the speed of a match, which a local match's player sets, and the rate its server
/// sustains, which caps the speed's: every server holds one, and a local match's client shares
/// its server's, whose pause it applies to its own clock every frame (08-sessions.md, A server
/// plays at the rate it sustains, and its clients at its rate). None of it enters the log.
#[derive(Debug)]
pub struct Pace {
    paused: AtomicBool,
    /// The speed's place in `PaceSpeed::ALL`.
    speed: AtomicU8,
    /// The rate the server sustains, in whole hertz; 0 until it measured one.
    sustained_hz: AtomicU32,
}

/// A local match's game speed: its timelines' rate is the session's times the speed, and the
/// sim's rate stays the session's (08-sessions.md, The pace sets the tick rate).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, EnumAll)]
pub enum PaceSpeed {
    Half,
    #[default]
    Normal,
    Double,
    Quadruple,
    /// Sixteen times, which the rate its server sustains caps (08-sessions.md, A run plays as fast
    /// as its server sustains).
    Fastest,
}

/// The console's speed of a local match, the pace's.
impl From<PaceSpeed> for GameSpeed {
    fn from(speed: PaceSpeed) -> Self {
        match speed {
            PaceSpeed::Half => Self::Half,
            PaceSpeed::Normal => Self::Normal,
            PaceSpeed::Double => Self::Double,
            PaceSpeed::Quadruple => Self::Quadruple,
            PaceSpeed::Fastest => Self::Fastest,
        }
    }
}

/// The pace's speed of the console's.
impl From<GameSpeed> for PaceSpeed {
    fn from(speed: GameSpeed) -> Self {
        match speed {
            GameSpeed::Half => Self::Half,
            GameSpeed::Normal => Self::Normal,
            GameSpeed::Double => Self::Double,
            GameSpeed::Quadruple => Self::Quadruple,
            GameSpeed::Fastest => Self::Fastest,
        }
    }
}

impl Default for Pace {
    fn default() -> Self {
        Self {
            paused: AtomicBool::new(false),
            speed: AtomicU8::new(PaceSpeed::Normal as u8),
            sustained_hz: AtomicU32::new(0),
        }
    }
}

impl Pace {
    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::Relaxed)
    }

    pub fn set_paused(&self, paused: bool) {
        self.paused.store(paused, Ordering::Relaxed);
    }

    pub fn speed(&self) -> PaceSpeed {
        PaceSpeed::ALL[usize::from(self.speed.load(Ordering::Relaxed))]
    }

    pub fn set_speed(&self, speed: PaceSpeed) {
        self.speed.store(speed as u8, Ordering::Relaxed);
    }

    /// The server measured that it sustains `hz`.
    pub fn sustain(&self, hz: NonZeroU32) {
        self.sustained_hz.store(hz.get(), Ordering::Relaxed);
    }

    /// The rate a match's timelines run at, whose session's rate is `session`: its speed's, at
    /// most the rate its server sustains.
    pub fn rate(&self, session: TickRate) -> TickRate {
        let speed = self.speed().rate(session);
        NonZeroU32::new(self.sustained_hz.load(Ordering::Relaxed))
            .map_or(speed, |hz| speed.min(TickRate::hertz(hz)))
    }

    /// Starts a console's run: plays on at the fastest speed, and gives the speed before, which
    /// the run's end sets again (08-sessions.md, A run plays as fast as its server sustains).
    pub fn start_run(&self) -> PaceSpeed {
        let before = self.speed();
        self.set_speed(PaceSpeed::Fastest);
        self.set_paused(false);
        before
    }

    /// Ends a console's run: pauses, at the speed `before` it.
    pub fn end_run(&self, before: PaceSpeed) {
        self.set_paused(true);
        self.set_speed(before);
    }
}

impl PaceSpeed {
    /// The rate at this speed of a session whose rate is `rate`, exact: half of 21 Hz is 21 ticks
    /// every 2 s.
    pub const fn rate(self, rate: TickRate) -> TickRate {
        let (ticks, seconds) = match self {
            Self::Half => (1, 2),
            Self::Normal => (1, 1),
            Self::Double => (2, 1),
            Self::Quadruple => (4, 1),
            Self::Fastest => (16, 1),
        };
        TickRate::new(times(rate.ticks(), ticks), times(rate.seconds(), seconds))
    }
}

/// `count` times a speed's factor `by`.
const fn times(count: NonZeroU32, by: u32) -> NonZeroU32 {
    match count.checked_mul(NonZeroU32::new(by).expect("a speed's factor is not 0")) {
        Some(product) => product,
        None => panic!("a session's rate at a speed fits u32"),
    }
}

#[cfg(test)]
mod tests;
