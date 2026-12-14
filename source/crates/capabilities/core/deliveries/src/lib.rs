//! Deliveries: what a cast or a weapon sends to its target, as a projectile or an area carries
//! it, and what it does as it arrives.

// A float's rounding and its NaNs differ by target and by a thread's flags, so the sim computes
// in none (07-determinism-core.md, One step: an `i128`, rounded once).
#![warn(clippy::float_arithmetic)]

use bevy_ecs::schedule::SystemSet;
use bevy_ecs::world::World;
use campfire_actions::{ActionBook, ActionsSystems, OnEnd, OnHit, UnslottedCast};
use campfire_common::EnumAll;
use campfire_declarations::{Declarations, InstallCx, Module, ModuleSystems, SetPlace};
use campfire_script::{ApiVersion, Status};
use campfire_sim::{Breach, Capability, Position, SimSystems, SimWorld};
use campfire_units::{BodyUnit, ForcedMove};

use crate::deliveries_api::DeliveriesApi;
use crate::delivery_hooks::DeliveryHooks;

mod dash_delivering;
mod delivered;
mod deliverers;
mod deliveries_api;
mod delivering;
mod delivery_hooks;
mod delivery_queue;
mod delivery_spawner;

pub use crate::dash_delivering::DashDelivering;
pub use crate::delivered::{AttackShot, Delivered, DeliveredPayload};
pub use crate::deliverers::Deliverers;
pub use crate::delivering::{Delivering, Launcher};
pub use crate::delivery_queue::{DashEnd, DeliveryQueue};
pub use crate::delivery_spawner::{DeliverySpawner, NewDelivery};

/// The deliveries' module: the hooks that what they reached runs.
#[derive(Debug)]
pub struct Deliveries;

/// The steps of `deliveries`.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash, EnumAll)]
pub enum DeliverySystems {
    /// What the deliveries reached runs their actions' hooks, and the deliveries that ended
    /// run theirs.
    Deliver,
    /// Once the tick's deaths ran their actions: the deliveries those set out take off.
    AfterDeaths,
}

impl ModuleSystems for DeliverySystems {
    const ALL: &'static [Self] = &Self::ALL;

    fn place(self) -> SetPlace {
        match self {
            Self::Deliver => SetPlace::at(ActionsSystems::Deliver),
            Self::AfterDeaths => {
                SetPlace::stage(SimSystems::Resolve).after(ActionsSystems::Resolve)
            }
        }
    }
}

impl Module for Deliveries {
    const CAPABILITY: Option<Capability> = None;
    const NEEDS: &'static [Capability] = &[];
    const USES: &'static [Capability] = &[];
    type Systems = DeliverySystems;

    fn declare<D: Declarations>(d: &mut D) {
        d.scratch::<DeliveryQueue>();
        d.component::<DashDelivering>();
        d.state::<BodyUnit, DashDelivering>();
        d.require::<DashDelivering, ForcedMove>();
        d.check::<DashDelivering>(Self::dashes_known);
        d.api(DeliveriesApi::register);
        d.hook::<OnHit>(Status::Runs(ApiVersion::FIRST));
        d.hook::<OnEnd>(Status::Runs(ApiVersion::FIRST));
    }

    /// Adds the deliveries' hooks to a match whose modules call for them, as a module that sets a
    /// delivery out or calls one does: in `DeliverySystems::Deliver`, after the deliveries move.
    fn install(cx: &mut InstallCx<'_, Self::Systems>) {
        if !cx.calls_for::<Deliverers>() {
            return;
        }
        cx.scripted(DeliverySystems::Deliver, DeliveryHooks::deliver);
        cx.unscripted(DeliverySystems::Deliver, DeliveryHooks::end);
    }
}

impl Deliveries {
    /// Sets out the delivery of each of `casts`, in their order, of an action that has one: from
    /// its caster's place at what it reached, as a slotted cast's sets out from its caster; none
    /// for a caster that is gone. The casts ran their `on_resolve` before.
    pub fn set_out(world: &mut World, casts: &[UnslottedCast]) {
        for &UnslottedCast { cast, reached, .. } in casts {
            let book = world.resource::<ActionBook>();
            let Some(delivery) = book.get(cast.action).and_then(|action| action.delivery) else {
                continue;
            };
            let from = world.entity_of(cast.caster).map(|entity| {
                world
                    .get::<Position>(entity)
                    .expect("a unit stands at a position")
                    .get()
            });
            let Some(from) = from else {
                continue;
            };
            let by = Delivering {
                source: cast.caster,
                action: cast.action,
                rank: cast.rank,
                start: None,
                launch: None,
            };
            let deliver = world.resource::<Deliverers>().of(delivery.capability);
            deliver(world, Launcher { by, delivery }, from, reached);
        }
    }

    /// The restore check of each dash that delivers an action: its unit dashes, and its action
    /// at its rank is in the book, whose hooks the dash's end runs.
    fn dashes_known(world: &World) -> Result<(), Breach> {
        let book = world.resource::<ActionBook>();
        Breach::first(world, |entity| {
            let Some(dash) = world.get::<DashDelivering>(entity) else {
                return false;
            };
            let dashes = matches!(
                world.get::<ForcedMove>(entity),
                Some(ForcedMove::Dash { .. })
            );
            !dashes || !book.is_ranked(dash.by.action, dash.by.rank)
        })
    }
}

#[cfg(feature = "internals")]
pub mod internals {
    use bevy_ecs::bundle::{Bundle, NoBundleEffect};
    use bevy_ecs::system::RunSystemOnce;
    use bevy_ecs::world::World;
    use campfire_math::Vec3;
    use campfire_sim::StableId;
    use campfire_values::UnitType;

    use crate::Deliveries;
    use crate::delivery_spawner::{DeliverySpawner, NewDelivery};

    impl Deliveries {
        /// Spawns a delivery of `unit_type` for `source` at `position`, with `parts`, which make it
        /// one, as an action's delivery spawns: its stable id.
        pub fn spawn_of<B: Bundle<Effect: NoBundleEffect>>(
            world: &mut World,
            source: StableId,
            unit_type: UnitType,
            position: impl Into<Vec3>,
            parts: B,
        ) -> StableId {
            let position = position.into();
            let mut parts = Some(parts);
            let spawn = move |mut spawner: DeliverySpawner<'_, '_>| {
                let parts = parts.take().expect("one spawn");
                let delivery = NewDelivery {
                    source,
                    unit_type,
                    position,
                    id: None,
                };
                spawner.spawn(delivery, |_| parts)
            };
            world
                .run_system_once(spawn)
                .expect("the spawn runs")
                .expect("its source stands")
        }
    }
}
