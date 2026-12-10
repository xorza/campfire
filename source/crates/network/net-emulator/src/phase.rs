use campfire_net_core::Instant;

use crate::link_model::LinkModel;
use crate::phase_mode::PhaseMode;
use crate::probability::Probability;

/// From `start` on the wire clock, a direction follows `model` in `mode`, until the next phase.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Phase {
    pub start: Instant,
    pub model: LinkModel,
    pub mode: PhaseMode,
}

impl Phase {
    /// No packet arrives from `start`.
    pub const fn outage(start: Instant) -> Self {
        Self {
            start,
            model: LinkModel::perfect().with_fixed_loss(Probability::ALWAYS),
            mode: PhaseMode::Pass,
        }
    }

    /// Packets sent from `start` follow `model` and wait for the next phase's start.
    pub const fn stall(start: Instant, model: LinkModel) -> Self {
        Self {
            start,
            model,
            mode: PhaseMode::Hold,
        }
    }

    /// From `start`, packets follow `model` again.
    pub const fn recovery(start: Instant, model: LinkModel) -> Self {
        Self {
            start,
            model,
            mode: PhaseMode::Pass,
        }
    }
}
