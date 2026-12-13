use campfire_sim::StableId;
use serde::{Deserialize, Serialize};

use crate::action_slots::action_progress::attack_target::AttackTarget;
use crate::action_slots::action_progress::pre_attack::PreAttack;
use crate::attack_aim::AttackAim;

/// What a unit's attacks aim at, and what is chosen and prepared against it: the slot of the
/// weapon combat chose this tick, and the pre-attack of a weapon at that aim, which both go with
/// the aim they are of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct HeldAim {
    pub(super) at: AimedAt,
    pub(super) weapon: Option<u8>,
    pub(super) pre_attack: Option<PreAttack>,
}

/// What a unit's attacks aim at: its attack target, or, while it has none, the enemy its turret
/// aims at (04-capabilities/combat.md, A turret has its own target).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum AimedAt {
    Attack(AttackTarget),
    Turret(StableId),
}

impl HeldAim {
    /// The aim at `at`, with no weapon chosen and no pre-attack.
    pub(super) const fn at(at: AimedAt) -> Self {
        Self {
            at,
            weapon: None,
            pre_attack: None,
        }
    }

    pub(super) const fn aim(&self) -> AttackAim {
        match self.at {
            AimedAt::Attack(target) => target.aim(),
            AimedAt::Turret(unit) => AttackAim::Enemy(unit),
        }
    }
}
