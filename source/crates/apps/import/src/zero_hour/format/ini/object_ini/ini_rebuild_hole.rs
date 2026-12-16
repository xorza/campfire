use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;

/// An object's `RebuildHoleBehavior`, as its lines write it: the object of the worker it makes,
/// `WorkerObjectName`, none for none named; the milliseconds it waits for each worker,
/// `WorkerRespawnDelay`; and the share of its most life it heals a second,
/// `HoleHealthRegen%PerSecond`, each its module data's start when absent.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct IniRebuildHole {
    pub(crate) worker: Option<String>,
    pub(crate) worker_delay_ms: f32,
    pub(crate) regen_share: f32,
}

impl Default for IniRebuildHole {
    /// The module as `RebuildHoleBehaviorModuleData` starts: of no worker, of no wait, healing a
    /// tenth of its most life a second.
    fn default() -> Self {
        Self {
            worker: None,
            worker_delay_ms: 0.0,
            regen_share: 0.1,
        }
    }
}

impl IniRebuildHole {
    /// Reads a line of the module: whether it is one of its fields.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        match word {
            "workerobjectname" => self.worker = at.named()?.map(str::to_owned),
            "workerrespawndelay" => self.worker_delay_ms = at.real()?,
            "holehealthregen%persecond" => self.regen_share = at.percent()?,
            _ => return Ok(false),
        }
        Ok(true)
    }
}
