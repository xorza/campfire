use bevy_ecs::entity::Entity;
use campfire_actions::{ChargeRule, Price};
use campfire_common::Ticks;
use campfire_math::{Num, Vec3};
use campfire_units::{Body, PoolCost, WalkGoal};
use campfire_values::{Rank, UnitType};

/// What a builder does with its build order this tick.
#[derive(Debug, Clone, Copy)]
pub enum Step {
    /// It walks to the point of its target's box nearest it, into its site once one stands.
    Walk(WalkGoal),
    /// It stays: a builder of its site, in range.
    Build,
    /// It takes its `builder` site, of this entity, which no other builder holds, and builds it.
    Take(Entity),
    /// Its order ends.
    End,
    /// Its build starts, its site spawning.
    Start(StartingBuild),
}

/// A build that starts: the building's type, place and body, and what it pays and spends, its
/// resources at its player's price.
#[derive(Debug, Clone, Copy)]
pub struct StartingBuild {
    pub(super) unit_type: UnitType,
    pub position: Vec3,
    pub(super) angle: Num,
    pub(super) body: Body,
    pub(super) cost: PoolCost,
    pub(super) price: Price,
    pub(super) cooldown: Ticks,
    pub(super) charges: Option<ChargeRule>,
    pub rank: Rank,
}
