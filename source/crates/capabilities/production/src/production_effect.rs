use bevy_ecs::world::World;
use campfire_common::PlayerSlot;
use campfire_players::PlayersWorld;
use campfire_script::{Effect, EffectKind, Frame};
use campfire_sim::{SimWorld, StableId};

use crate::node::Node;
use crate::power_outage::PowerOutage;

/// A change of production a call queued.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ProductionEffect {
    /// The power of `player` is cut to `outage`'s end, or to the end of the one it holds when that
    /// is later (04-capabilities/production.md, An outage cuts a player's power).
    Outage {
        player: PlayerSlot,
        outage: PowerOutage,
    },
    /// What the node `unit` holds set to `amount`; nothing to a unit that is no node.
    NodeAmount { unit: StableId, amount: u32 },
}

impl Effect for ProductionEffect {
    const KIND: EffectKind = EffectKind::Change;

    fn apply(self, world: &mut World, _: &mut Frame) {
        match self {
            Self::Outage { player, outage } => {
                let Some(player) = world.player_entity(player) else {
                    return;
                };
                let held = world.get::<PowerOutage>(player).copied();
                let outage = held.map_or(outage, |held| held.joined(outage));
                world.entity_mut(player).insert(outage);
            }
            Self::NodeAmount { unit, amount } => {
                let node = world
                    .entity_of(unit)
                    .and_then(|unit| world.get_mut::<Node>(unit));
                if let Some(mut node) = node {
                    node.set_amount(amount);
                }
            }
        }
    }
}
