use campfire_common::Tick;
use campfire_values::{ActionId, ActionStart, Rank};
use serde::{Deserialize, Serialize};

use crate::rank_values::RankValues;
use crate::slot_aim::SlotAim;

/// A started order: the tick it resolves in, how it started, and the rank of its action it
/// started with, which it keeps to its end whatever its slot learns since
/// (04-capabilities/actions.md, A cast keeps the rank it started with).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartedOrder {
    pub resolves_at: Tick,
    pub start: ActionStart,
    pub rank: Rank,
}

/// A started cast that resolves now: its call, and the rank it started with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DueCast {
    pub call: ActionCall,
    pub rank: Rank,
}

/// A call of a started action: the action and its target, and how the action started.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionCall {
    pub aim: SlotAim,
    pub start: ActionStart,
}

impl ActionCall {
    /// Whether its target lies within the world's bound and its start holds what one can, as a
    /// restore checks them.
    pub(crate) fn check(self) -> bool {
        self.aim.target.within_bound() && self.start.check()
    }
}

/// A cast that resolved: its action and the action its player keeps its cooldown under, when its
/// player keeps it, its call, at the target its check gave, its rank, and its action's values at
/// that rank.
#[derive(Debug, Clone, Copy)]
pub struct ResolvedCast {
    pub action: ActionId,
    pub kept: Option<ActionId>,
    pub call: ActionCall,
    pub rank: Rank,
    pub values: RankValues,
}
