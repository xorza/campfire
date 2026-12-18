use std::num::NonZeroU32;

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_declarations::{BookCx, BookError, ById, ByIdBuilder, PerId};
use campfire_sim::{SimComponent, StableId};
use campfire_states::{Replication, SentPredicted};
use campfire_units::UnitEntity;
use campfire_values::UnitType;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::node_data::NodeData;

/// A node workers gather from: what it holds, the worker that gathers it now, one at a time, and
/// whether it is crippled, which follows from its life and its type's crippling
/// (04-capabilities/production.md, A node may be crippled).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Node {
    amount: u32,
    holder: Option<StableId>,
    crippled: bool,
}

impl Node {
    pub const fn new(amount: u32) -> Self {
        Self {
            amount,
            holder: None,
            crippled: false,
        }
    }

    /// Whether no worker takes from it now.
    pub const fn crippled(self) -> bool {
        self.crippled
    }

    pub(crate) const fn cripple(&mut self, crippled: bool) {
        self.crippled = crippled;
    }

    pub const fn amount(self) -> u32 {
        self.amount
    }

    pub(crate) const fn set_amount(&mut self, amount: u32) {
        self.amount = amount;
    }

    pub const fn holder(self) -> Option<StableId> {
        self.holder
    }

    pub(crate) const fn hold(&mut self, holder: Option<StableId>) {
        self.holder = holder;
    }

    /// What a take of `take` takes: `take`, or what is left.
    pub(crate) fn taken(self, take: NonZeroU32) -> u32 {
        take.get().min(self.amount)
    }

    /// Takes `take` from what it holds, or what is left: what was taken.
    pub fn take(&mut self, take: NonZeroU32) -> u32 {
        let taken = self.taken(take);
        self.amount -= taken;
        taken
    }
}

impl SimComponent for Node {
    const NAME: &'static str = "production.node";
    type Host = UnitEntity;

    // An amount of any size, and a holder by any stable id, which the loop finds or not.
    fn check(&self, _: &World, _: Entity) -> bool {
        true
    }
}

impl Replication for Node {
    const KIND: DataKind = DataKind::Unit;
    type Sending = SentPredicted;
}

impl PerId<UnitType> for Node {
    const SCRIPTS_ONLY: bool = false;
}

impl Node {
    /// What each node type that stands holds as its unit spawns.
    pub fn book(cx: &BookCx<'_>) -> Result<ById<UnitType, Self>, BookError> {
        let mut book = ByIdBuilder::default();
        for unit in cx.standing() {
            if let Some(node) = unit.data.section::<NodeData>() {
                book.set(unit.unit_type, Self::new(node.amount.get()));
            }
        }
        Ok(book.build())
    }
}
