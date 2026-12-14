use campfire_actions::SlotTime;
use campfire_client_files::{DoorDrive, DoorStage};
use campfire_common::{Tick, Ticks};
use campfire_sim::MatchRate;
use campfire_values::ActionId;

/// A type's first door or its deploy, `drives`, which its unit's slot of `action` drives, its
/// times in milliseconds (02-engine-core.md, A door may follow its action's cooldown).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LookDoor {
    pub(crate) action: ActionId,
    pub(crate) drives: DoorDrive,
    pub(crate) lead_ms: u32,
    pub(crate) opening_ms: u32,
    pub(crate) open_ms: u32,
    pub(crate) closing_ms: u32,
}

/// A door's stage at a tick, none while it is closed, and whether the stage holds until its
/// slot's times change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DoorAt {
    pub(crate) stage: Option<DoorStage>,
    pub(crate) settled: bool,
}

impl LookDoor {
    /// Its stage at `now`, at `rate`, of a slot at `time` whose last use the client saw at
    /// `used`: open while the slot is ready, as `MissileLauncherBuildingUpdate::update` pops the
    /// door open; else open for its open time from the use and closing for its closing time after
    /// that, as `initiateIntentToDoSpecialPower` holds it; else open within its lead of the ready
    /// tick, and opening within its opening time before that, on the slot's clock, which stands
    /// while its cooldown waits, as `ParticleUplinkCannonUpdate::update` deploys its antenna
    /// `ReadyDelayTime` before its power is ready; else closed. A ready slot's door, an open one
    /// and a waiting slot's hold their stage until the slot's times change.
    pub(crate) fn at(
        self,
        time: SlotTime,
        used: Option<Tick>,
        now: Tick,
        rate: MatchRate,
    ) -> DoorAt {
        let ticks = |ms: u32| -> Ticks {
            rate.ticks(u64::from(ms))
                .expect("a u32 of milliseconds at a u32 rate counts in a u64 of ticks")
        };
        let clock = time.waits_from.unwrap_or(now);
        let waits = time.waits_from.is_some();
        let Some(left) = time
            .ready_at
            .since(clock)
            .filter(|left| *left > Ticks::ZERO)
        else {
            return DoorAt {
                stage: Some(DoorStage::Open),
                settled: true,
            };
        };
        if let Some(used) = used {
            let closing_at = used.after(ticks(self.open_ms));
            if now < closing_at {
                return DoorAt {
                    stage: Some(DoorStage::Open),
                    settled: false,
                };
            }
            if now < closing_at.after(ticks(self.closing_ms)) {
                return DoorAt {
                    stage: Some(DoorStage::Closing),
                    settled: false,
                };
            }
        }
        let lead = ticks(self.lead_ms);
        if left <= lead {
            return DoorAt {
                stage: Some(DoorStage::Open),
                settled: true,
            };
        }
        let opening = left.get() <= lead.get() + ticks(self.opening_ms).get();
        DoorAt {
            stage: opening.then_some(DoorStage::Opening),
            settled: waits,
        }
    }
}

#[cfg(test)]
mod tests;
