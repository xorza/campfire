use core::num::NonZeroU8;

use campfire_common::Tick;
use campfire_math::Vec3;
use campfire_sim::StableId;
use campfire_values::ModifierId;
use serde::{Deserialize, Serialize};

use crate::attack_aim::AttackAim;

/// What a unit's attacks aim at, and what gave it (04-capabilities/control.md, A scanned target
/// holds only in reach). Only an order forces an aim or aims at the ground
/// (04-capabilities/combat.md, A forced attack regards its target as an enemy), which its
/// constructors keep.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttackTarget {
    aim: AttackAim,
    source: TargetSource,
}

/// What gave a unit its attack target: an order, which it chases; its idle scan, which it
/// drops once no weapon of it reaches the target; an ally's call to retaliate, which it chases
/// to its leash from where it stood, `from`, until the tick `until`, and then walks back
/// (04-capabilities/control.md, A retaliation's target is chased to its leash); or a unit's call
/// for help, which it chases as an order's and drops once it fired its `shots` left at it
/// (04-capabilities/combat.md, An attack may ask for help); or an ability's effect, which it
/// chases as an order's while it holds the modifier `modifier`, and drops once it fired its
/// `shots` left at it, when the effect counts them (04-capabilities/combat.md, An ability may
/// give its unit a target).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TargetSource {
    Order,
    Scan,
    Retaliation {
        from: Vec3,
        until: Tick,
    },
    Assist {
        shots: NonZeroU8,
    },
    Ability {
        modifier: ModifierId,
        shots: Option<NonZeroU8>,
    },
}

impl AttackTarget {
    /// `aim`, as an order names it: an enemy, a forced unit or the ground.
    pub const fn ordered(aim: AttackAim) -> Self {
        Self {
            aim,
            source: TargetSource::Order,
        }
    }

    /// The enemy `unit`, as an ally's call to retaliate names it, to a unit that stands at `from`,
    /// chased until the tick `until`.
    pub const fn retaliated(unit: StableId, from: Vec3, until: Tick) -> Self {
        Self {
            aim: AttackAim::Enemy(unit),
            source: TargetSource::Retaliation { from, until },
        }
    }

    /// The enemy `unit`, as a unit's call for help names it, for `shots` shots.
    pub const fn assisted(unit: StableId, shots: NonZeroU8) -> Self {
        Self {
            aim: AttackAim::Enemy(unit),
            source: TargetSource::Assist { shots },
        }
    }

    /// `aim`, an enemy or the ground, as an ability's effect gives it, attacked while its unit
    /// holds `modifier`, for `shots` shots when it counts them.
    pub const fn given(aim: AttackAim, modifier: ModifierId, shots: Option<NonZeroU8>) -> Self {
        Self {
            aim,
            source: TargetSource::Ability { modifier, shots },
        }
    }

    /// The target as its unit holds it after a shot at it: of the shots it counts one fewer, none
    /// once it fired the last; any other the same.
    pub const fn fired(self) -> Option<Self> {
        let source = match self.source {
            TargetSource::Assist { shots } => match NonZeroU8::new(shots.get() - 1) {
                Some(shots) => TargetSource::Assist { shots },
                None => return None,
            },
            TargetSource::Ability {
                modifier,
                shots: Some(shots),
            } => match NonZeroU8::new(shots.get() - 1) {
                Some(shots) => TargetSource::Ability {
                    modifier,
                    shots: Some(shots),
                },
                None => return None,
            },
            source => source,
        };
        Some(Self { source, ..self })
    }

    /// The enemy `unit`, as a unit's idle scan finds it.
    pub const fn scanned(unit: StableId) -> Self {
        Self {
            aim: AttackAim::Enemy(unit),
            source: TargetSource::Scan,
        }
    }

    pub const fn aim(self) -> AttackAim {
        self.aim
    }

    pub const fn source(self) -> TargetSource {
        self.source
    }
}
