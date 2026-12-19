use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::query::{Changed, Without};
use bevy_ecs::system::{Local, ParamSet, Query, Res, ResMut};
use bevy_ecs::world::World;
use campfire_common::{Tick, Ticks};
use campfire_declarations::ById;
use campfire_sim::{
    DueIndex, DueUnit, SimComponent, SimTick, StableId, TimedKept, TimedProcess, TimedRuns,
};
use campfire_states::{Replication, SentPredicted};
use campfire_stats::{Held, HeldModifiers};
use campfire_units::{Dead, Destination, UnitEntity};
use campfire_values::{Rank, UnitType};
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::deploy::Deploy;

/// Where a unit of a type that deploys stands in its deploy: packed, unpacking until `done_at`,
/// deployed, or packing until `done_at`, as `DeployStyleAIUpdate`'s states are. Every unit of such
/// a type holds it from its spawn, packed, and its insert hook pushes a unit under way into the
/// index of the deploys due, a restore's and a client's rollback's alike
/// (04-capabilities/combat.md, A type may deploy to attack).
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[component(on_insert = DueIndex::<Self>::pushed)]
pub enum Deployment {
    #[default]
    Packed,
    Unpacking {
        done_at: Tick,
    },
    Deployed,
    Packing {
        done_at: Tick,
    },
}

/// A deploy's step: the state it moves to, and the tick that state comes due at, none for one
/// that is no step under way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DeployStep {
    pub(crate) state: Deployment,
    pub(crate) due: Option<Tick>,
}

/// An unpack or a pack comes due in its tick, on a predicting client too, which starts its own
/// units' attacks.
impl TimedProcess for Deployment {
    const RUNS: TimedRuns = TimedRuns::EveryRole;
    const KEPT: TimedKept = TimedKept::BySetters;
    type Parts = &'static Self;
    type Books = ();

    fn due((): &(), deployment: &Self) -> Option<Tick> {
        match *deployment {
            Self::Unpacking { done_at } | Self::Packing { done_at } => Some(done_at),
            Self::Packed | Self::Deployed => None,
        }
    }
}

impl Deployment {
    /// Whether its unit stands deployed, which alone starts an attack.
    pub const fn deployed(self) -> bool {
        matches!(self, Self::Deployed)
    }

    /// Whether its unit holds its deploy's modifier: from its unpack to the end of its pack.
    pub const fn holds(self) -> bool {
        !matches!(self, Self::Packed)
    }

    /// Its unpack at `now`, by `deploy`: a packed unit unpacks over the whole unpack, and a packing
    /// one turns back, unpacking the share of the unpack its pack undid, as `DeployStyleAIUpdate`
    /// mirrors a deploy it reverses; none for a unit unpacking or deployed.
    pub(crate) fn unpacked(self, now: Tick, deploy: &Deploy) -> Option<DeployStep> {
        let ticks = match self {
            Self::Packed => deploy.unpack,
            Self::Packing { done_at } => Self::mirrored(now, done_at, deploy.pack, deploy.unpack),
            Self::Unpacking { .. } | Self::Deployed => return None,
        };
        Some(Self::step(
            now,
            ticks,
            |done_at| Self::Unpacking { done_at },
            Self::Deployed,
        ))
    }

    /// Its pack at `now`, by `deploy`: a deployed unit packs over the whole pack, and an unpacking
    /// one turns back, packing the share of the pack its unpack did; none for a unit packing or
    /// packed.
    pub(crate) fn packed(self, now: Tick, deploy: &Deploy) -> Option<DeployStep> {
        let ticks = match self {
            Self::Deployed => deploy.pack,
            Self::Unpacking { done_at } => Self::mirrored(now, done_at, deploy.unpack, deploy.pack),
            Self::Packing { .. } | Self::Packed => return None,
        };
        Some(Self::step(
            now,
            ticks,
            |done_at| Self::Packing { done_at },
            Self::Packed,
        ))
    }

    /// The state at `now` of a step of `ticks`: under way until it ends, or `done` at once for a
    /// step of none.
    fn step(now: Tick, ticks: Ticks, under_way: fn(Tick) -> Self, done: Self) -> DeployStep {
        if ticks == Ticks::ZERO {
            return DeployStep {
                state: done,
                due: None,
            };
        }
        let done_at = now.after(ticks);
        DeployStep {
            state: under_way(done_at),
            due: Some(done_at),
        }
    }

    /// The ticks of a step of `to` that undo, at `now`, the share a step of `of` that ends at
    /// `done_at` did, rounded up, so a turn back takes no less than its share.
    fn mirrored(now: Tick, done_at: Tick, of: Ticks, to: Ticks) -> Ticks {
        let left = done_at.since(now).unwrap_or(Ticks::ZERO).get();
        let of = of.get();
        debug_assert!(of > 0, "a step under way takes ticks");
        debug_assert!(left <= of, "a step under way ends within its ticks");
        let done = u128::from(of - left) * u128::from(to.get());
        let ticks = done.div_ceil(u128::from(of));
        Ticks::new(u64::try_from(ticks).expect("a share of a step's ticks fits its ticks"))
    }

    /// Ends each step due at the tick's start, an unpack deployed and a pack packed, a dead unit's
    /// too, which no index holds once it lives again, then packs
    /// each unit unpacking or deployed whose destination changed to one it walks to, as
    /// `DeployStyleAIUpdate` packs a unit that must move, before the attacks start, on every
    /// role: it visits the units the index of the deploys due holds and those whose destination
    /// changed (04-capabilities/combat.md, A type may deploy to attack).
    pub(crate) fn advance(
        (tick, deploys): (Res<'_, SimTick>, Res<'_, ById<UnitType, Deploy>>),
        mut index: ResMut<'_, DueIndex<Self>>,
        mut units: ParamSet<
            '_,
            '_,
            (
                Query<'_, '_, &mut Self>,
                Query<
                    '_,
                    '_,
                    (Entity, &StableId, &mut Self, &Destination, &UnitType),
                    (Without<Dead>, Changed<Destination>),
                >,
            ),
        >,
        mut due: Local<'_, Vec<DueUnit>>,
    ) {
        let now = tick.start();
        due.clear();
        index.take_due(now, &mut due);
        let mut stepping = units.p0();
        for &DueUnit { id, entity } in &*due {
            let Ok(mut deployment) = stepping.get_mut(entity) else {
                continue;
            };
            match *deployment {
                Self::Unpacking { done_at } if done_at <= now => *deployment = Self::Deployed,
                Self::Packing { done_at } if done_at <= now => *deployment = Self::Packed,
                // A turn back may end past the step it undoes, whose tick the index kept.
                Self::Unpacking { done_at } | Self::Packing { done_at } => {
                    index.push(done_at, id, entity);
                }
                Self::Packed | Self::Deployed => {}
            }
        }
        for (entity, &id, mut deployment, destination, &unit_type) in &mut units.p1() {
            if destination.get().is_none() {
                continue;
            }
            let deploy = deploys
                .get(unit_type)
                .expect("a unit that deploys is of a type of a deploy");
            let moved = deployment.packed(now, deploy);
            Self::moved(&mut deployment, moved, &mut index, id, entity);
        }
    }

    /// Writes `moved` to `deployment`, of the unit `id` of `entity`, and pushes the unit at the
    /// tick it comes due at into `index`; nothing for no step.
    pub(crate) fn moved(
        deployment: &mut Self,
        moved: Option<DeployStep>,
        index: &mut DueIndex<Self>,
        id: StableId,
        entity: Entity,
    ) {
        let Some(DeployStep { state, due }) = moved else {
            return;
        };
        *deployment = state;
        if let Some(at) = due {
            index.push(at, id, entity);
        }
    }

    /// Holds its type's deploy modifier on each living unit from its unpack to the end of its
    /// pack, from itself, before stats hold the tick's modifiers.
    pub(crate) fn hold(
        units: Query<'_, '_, (&StableId, &UnitType, &Self), Without<Dead>>,
        deploys: Res<'_, ById<UnitType, Deploy>>,
        mut held: ResMut<'_, HeldModifiers>,
    ) {
        for (&id, &unit_type, deployment) in &units {
            if !deployment.holds() {
                continue;
            }
            let deploy = deploys
                .get(unit_type)
                .expect("a unit that deploys is of a type of a deploy");
            held.hold(Held {
                target: id,
                modifier: deploy.modifier,
                source: Some(id),
                action: None,
                rank: Rank::FIRST,
            });
        }
    }
}

impl SimComponent for Deployment {
    const NAME: &'static str = "combat.deployment";
    type Host = UnitEntity;

    // Of a unit whose type deploys.
    fn check(&self, world: &World, entity: Entity) -> bool {
        let book = world.get_resource::<ById<UnitType, Deploy>>();
        world
            .get::<UnitType>(entity)
            .is_some_and(|&unit_type| book.is_some_and(|book| book.get(unit_type).is_some()))
    }
}

impl Replication for Deployment {
    const KIND: DataKind = DataKind::Unit;
    type Sending = SentPredicted;
}
