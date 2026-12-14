use crate::zero_hour::error::TimeError;
use crate::zero_hour::format::ini::object_ini::ini_uplink_cannon::IniUplinkCannon;
use crate::zero_hour::rules::game_time;

/// A cannon's times in the frames the game counts them in: its antenna's rise and its wait after
/// it for its power, its beam's travel, its firing and its width's grow, which its shrink takes
/// again (09-zero-hour.md, The Particle Cannon's beam is a unit its building drives).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct UplinkFrames {
    pub(crate) raise: u64,
    pub(crate) ready_delay: u64,
    pub(crate) travel: u64,
    pub(crate) firing: u64,
    pub(crate) grow: u64,
}

impl UplinkFrames {
    /// The times of `cannon`; an error for one the game does not count in frames.
    pub(crate) fn of(cannon: &IniUplinkCannon) -> Result<Self, TimeError> {
        let frames = game_time::frames_of_duration;
        Ok(Self {
            raise: frames(cannon.raise_ms)?,
            ready_delay: frames(cannon.ready_delay_ms)?,
            travel: frames(cannon.travel_ms)?,
            firing: frames(cannon.firing_ms)?,
            grow: frames(cannon.grow_ms)?,
        })
    }

    /// The milliseconds of `frames`, as the engine turns them back into the same frames.
    pub(crate) const fn ms(frames: u64) -> u64 {
        game_time::frames_ms(frames)
    }

    /// The frames from its beam's birth to its death: its firing and its shrink.
    pub(crate) const fn beam(self) -> u64 {
        self.firing + self.grow
    }

    /// The frames from its fire to its beam's death: its travel, its firing and its shrink.
    pub(crate) const fn life(self) -> u64 {
        self.travel + self.beam()
    }
}
