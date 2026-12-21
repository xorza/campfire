use bevy_ecs::world::World;
use campfire_common::{PlayerSlot, Ticks};
use campfire_math::Num;
use campfire_script::{Effect, EffectKind, Frame};
use campfire_sim::StableId;
use campfire_units::PoolId;
use campfire_values::ModifierId;

use crate::Stats;
use crate::applier::Applier;
use crate::carried_mut::CarriedMut;
use crate::given_params::GivenParams;
use crate::modifier_adds::{HeldModifierAdds, ModifierAdd};
use crate::modifier_book::ModifierBook;
use crate::modifier_handle::ModifierHandle;
use crate::purged::Purged;
use crate::stats_world::StatsWorld;

/// A change to a unit's modifiers that a call queued.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StatsEffect {
    /// Modifier `id` on `target`, for `duration` when the call names one, with the params it
    /// gives.
    Add {
        target: StableId,
        id: ModifierId,
        duration: Option<Ticks>,
        given: GivenParams,
    },
    /// Modifier `id` held by `player`, for the units it owns.
    AddPlayer { player: PlayerSlot, id: ModifierId },
    /// The end of `player`'s modifier `id`, if it holds it.
    RemovePlayer { player: PlayerSlot, id: ModifierId },
    /// The end of the instance of `id` from `source` on `carrier`.
    Remove {
        carrier: StableId,
        id: ModifierId,
        source: Option<StableId>,
    },
    /// The end of the applications of `carrier`'s modifiers that `ends` selects, whatever their
    /// source; an instance a hold keeps stays.
    Purge { carrier: StableId, ends: Purged },
    /// `amount` of `unit`'s `pool`, unscaled, when it lives.
    Restore {
        unit: StableId,
        pool: PoolId,
        amount: Num,
    },
    /// `unit`'s `pool` at `amount`, at most its maximum, when it lives.
    SetPool {
        unit: StableId,
        pool: PoolId,
        amount: Num,
    },
}

impl StatsEffect {
    /// `ctx.remove_modifier(m)`: the effect that ends the instance of `handle`, which the call now
    /// sees as gone.
    pub(crate) fn removing(handle: &ModifierHandle) -> Self {
        let mut data = handle.data();
        data.removed = true;
        Self::Remove {
            carrier: data.carrier,
            id: data.id,
            source: data.source,
        }
    }

    /// Applies the effect by `applier`: a call's, or a module's that is no call and holds the
    /// world alone.
    pub(crate) fn apply_world(self, world: &mut World, applier: Applier) {
        match self {
            Self::Add {
                target,
                id,
                duration,
                given,
            } => {
                let add = ModifierAdd {
                    target,
                    id,
                    applier,
                    duration,
                    given,
                };
                HeldModifierAdds::add(world, add);
            }
            Self::AddPlayer { player, id } => {
                world
                    .player_modifiers_mut(player)
                    .expect("a player of the session holds its modifiers")
                    .add(id);
            }
            Self::RemovePlayer { player, id } => {
                world
                    .player_modifiers_mut(player)
                    .expect("a player of the session holds its modifiers")
                    .remove(id);
            }
            Self::Remove {
                carrier,
                id,
                source,
            } => {
                CarriedMut::with_unit(world, carrier, |carried| carried.remove(id, source));
            }
            // An instance no hold keeps ends, and one a passive, an aura, an area or a player
            // holds stays, as its holder would apply it again; each upgrade that stays of a
            // modifier whose application ended lets go of its modifier
            // (04-capabilities/stats.md, A purge of a trigger lets its upgrades run again).
            Self::Purge { carrier, ends } => {
                let book = world.resource::<ModifierBook>().clone();
                let mut purged = Vec::new();
                CarriedMut::with_unit(world, carrier, |carried| {
                    carried.purge(|id| ends.ends(id, book.tags(id)), |id| purged.push(id));
                });
                Stats::reset_upgrades(world, carrier, &purged);
            }
            Self::Restore { unit, pool, amount } => Stats::restore(world, unit, pool, amount),
            Self::SetPool { unit, pool, amount } => {
                Stats::with_living_pools(world, unit, |pools| pools.set(pool, amount));
            }
        }
    }
}

/// From the call's acting unit, by its action at its rank.
impl Effect for StatsEffect {
    const KIND: EffectKind = EffectKind::Change;

    fn apply(self, world: &mut World, frame: &mut Frame) {
        let applier = Applier {
            source: frame.running().acting(),
            action: frame.running().action(),
            rank: frame.running().rank(),
            hold: None,
            side: frame
                .running()
                .acting()
                .and_then(|_| frame.running().allegiance()),
        };
        self.apply_world(world, applier);
    }
}
