use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::query::Without;
use bevy_ecs::system::{Commands, Local, Query, Res, ResMut};
use bevy_ecs::world::World;
use campfire_common::Tick;
use campfire_sim::{
    DueIndex, DueUnit, EntityIndex, Position, SimComponent, SimTick, TimedKept, TimedProcess,
    TimedRuns,
};
use campfire_states::{NotSent, Replication};
use campfire_units::{Dead, DeliveryEntity};
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::decoys::Decoys;
use crate::projectile::Projectile;

/// Whether a projectile's target's decoys drew it: not, due to turn at a tick, or turned, which
/// leaves it harmless (projectiles-that-can-be-shot.md, A type may throw decoys). It comes with
/// its projectile, from its launch's draw; its insert hook pushes its projectile into the index
/// of the turns due, a restore's too. State of the server alone.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[component(on_insert = DueIndex::<Self>::pushed)]
pub enum Decoyed {
    #[default]
    No,
    Due(Tick),
    Turned,
}

impl Decoyed {
    /// Whether it turned, so its hits and its end deliver nothing.
    pub(crate) const fn turned(self) -> bool {
        matches!(self, Self::Turned)
    }

    /// Turns each projectile due: toward the decoy of its target's last volley nearest its target
    /// on the ground, the lowest stable id of those as near, when one lives, else on at its target,
    /// harmless either way, as Zero Hour's `MissileAIUpdate` sets `m_noDamage` as its decoy's time
    /// comes and `CountermeasuresBehavior::calculateCountermeasureToDivertTo` finds the flare
    /// (projectiles-that-can-be-shot.md, A type may throw decoys).
    pub(crate) fn turn(
        (tick, index, mut dues, mut due): (
            Res<'_, SimTick>,
            Res<'_, EntityIndex>,
            ResMut<'_, DueIndex<Self>>,
            Local<'_, Vec<DueUnit>>,
        ),
        mut projectiles: Query<'_, '_, (&Projectile, &mut Self), Without<Dead>>,
        targets: Query<'_, '_, (&Position, &Decoys), Without<Dead>>,
        decoys: Query<'_, '_, &Position, Without<Dead>>,
        mut commands: Commands<'_, '_>,
    ) {
        let now = tick.start();
        due.clear();
        dues.take_due(now, &mut due);
        for &DueUnit { entity, .. } in &*due {
            let Ok((projectile, mut decoyed)) = projectiles.get_mut(entity) else {
                continue;
            };
            if !matches!(*decoyed, Self::Due(at) if at <= now) {
                continue;
            }
            *decoyed = Self::Turned;
            let target = projectile.flight().tracked();
            let held = target.and_then(|target| targets.get(index.get(target)?).ok());
            let Some((&target_at, target_decoys)) = held else {
                continue;
            };
            let nearest = target_decoys
                .last()
                .iter()
                .filter_map(|&decoy| {
                    let at = decoys.get(index.get(decoy)?).ok()?;
                    let far = target_at
                        .get()
                        .ground_offset(at.get())
                        .length_squared_bits();
                    Some((far, decoy))
                })
                .min();
            if let Some((_, decoy)) = nearest {
                commands.entity(entity).insert(projectile.toward(decoy));
            }
        }
    }
}

/// A projectile's turn comes due at its tick.
impl TimedProcess for Decoyed {
    const RUNS: TimedRuns = TimedRuns::Server;
    const KEPT: TimedKept = TimedKept::BySetters;
    type Parts = &'static Self;
    type Books = ();

    fn due((): &(), decoyed: &Self) -> Option<Tick> {
        match *decoyed {
            Self::Due(at) => Some(at),
            Self::No | Self::Turned => None,
        }
    }
}

impl SimComponent for Decoyed {
    const NAME: &'static str = "projectiles.decoyed";
    type Host = DeliveryEntity;

    // Only a projectile that tracks a unit is drawn; its decode keeps its tick within the limit.
    fn check(&self, world: &World, entity: Entity) -> bool {
        let tracks = world
            .get::<Projectile>(entity)
            .is_some_and(|projectile| projectile.flight().tracked().is_some());
        matches!(self, Self::No) || tracks
    }
}

impl Replication for Decoyed {
    const KIND: DataKind = DataKind::Server;
    type Sending = NotSent;
}
