use std::sync::atomic::{AtomicBool, Ordering};

use campfire_net_core::Random;

use crate::epoch::Epoch;
use crate::error::PortMapError;
use crate::map_io::MapIo;
use crate::map_times::MapTimes;

/// What one turn of the map gives each gateway and router it asks: the sockets and the clock it
/// asks them through, the map's stop, which ends the turn between two requests, its draws, its
/// waits, and where it keeps the gateway's time.
#[derive(Debug)]
pub(crate) struct MapTurn<'a> {
    pub(crate) io: &'a MapIo,
    pub(crate) stop: &'a AtomicBool,
    pub(crate) random: &'a mut Random,
    pub(crate) times: MapTimes,
    pub(crate) epoch: &'a mut Option<Epoch>,
}

impl MapTurn<'_> {
    /// An error once the map stopped.
    pub(crate) fn running(&self) -> Result<(), PortMapError> {
        if self.stop.load(Ordering::SeqCst) {
            return Err(PortMapError::Stopped);
        }
        Ok(())
    }

    /// Keeps the gateway's time, `seconds`, which a reply read now carried.
    pub(crate) fn read_epoch(&mut self, seconds: u32) {
        *self.epoch = Some(Epoch {
            seconds,
            read_at: self.io.now(),
        });
    }
}

#[cfg(test)]
pub(crate) mod fixture {
    use std::sync::Arc;

    use super::*;

    /// What a test's turn borrows: its sockets and clock, a stop the test may share and raise,
    /// draws of seed 0, its times, and the gateway's time as the turn's replies gave it.
    #[derive(Debug)]
    pub(crate) struct OwnedMapTurn {
        pub(crate) io: MapIo,
        pub(crate) stop: Arc<AtomicBool>,
        pub(crate) random: Random,
        pub(crate) times: MapTimes,
        pub(crate) epoch: Option<Epoch>,
    }

    impl OwnedMapTurn {
        pub(crate) fn new(io: MapIo, times: MapTimes) -> Self {
            Self {
                io,
                stop: Arc::new(AtomicBool::new(false)),
                random: Random::seeded(0),
                times,
                epoch: None,
            }
        }

        pub(crate) fn turn(&mut self) -> MapTurn<'_> {
            MapTurn {
                io: &self.io,
                stop: &self.stop,
                random: &mut self.random,
                times: self.times,
                epoch: &mut self.epoch,
            }
        }
    }
}
