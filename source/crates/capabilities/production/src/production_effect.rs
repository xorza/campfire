use bevy_ecs::world::World;
use campfire_common::PlayerSlot;
use campfire_players::PlayersWorld;
use campfire_script::{Effect, EffectKind, Frame};

use crate::power_outage::PowerOutage;

/// A change of production a call queued.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ProductionEffect {
    /// The power of `player` is cut to `outage`'s end, or to the end of the one it holds when that
    /// is later (capture-hack-and-sabotage.md, A sabotage cuts its player's power).
    Outage {
        player: PlayerSlot,
        outage: PowerOutage,
    },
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
        }
    }
}
