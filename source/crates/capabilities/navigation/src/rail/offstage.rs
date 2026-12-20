use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::entity_disabling::Disabled;
use bevy_ecs::lifecycle::HookContext;
use bevy_ecs::world::{DeferredWorld, World};
use campfire_declarations::MatchFacts;
use campfire_sim::SimComponent;
use campfire_states::{Replication, SentOnInsert};
use campfire_units::UnitEntity;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

/// Marks a railcar out of sight: before the start of its rail, past its end or on a covered
/// stretch, where its body meets nothing (04-capabilities/navigation.md, A railcar off its rail is
/// unseen). Its hooks give it Bevy's `Disabled` in a client's match and take it back, as a rider's
/// do, so the client neither draws nor selects it, while the server's scripts reach it as ever, and
/// a copy of the state alone, of no match's facts, as a server's checkpoints keep, holds it as the
/// server does.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[component(immutable, on_insert = Self::hide, on_remove = Self::show)]
pub struct Offstage;

impl Offstage {
    fn hide(mut world: DeferredWorld<'_>, context: HookContext) {
        let client = world
            .get_resource::<MatchFacts>()
            .is_some_and(|facts| !facts.role.computes_state());
        if client {
            world.commands().entity(context.entity).insert(Disabled);
        }
    }

    /// One that comes on, or is despawned, shows again; a despawned one is gone by then.
    fn show(mut world: DeferredWorld<'_>, context: HookContext) {
        world
            .commands()
            .entity(context.entity)
            .try_remove::<Disabled>();
    }
}

impl SimComponent for Offstage {
    const NAME: &'static str = "navigation.offstage";
    type Host = UnitEntity;

    fn check(&self, _: &World, _: Entity) -> bool {
        true
    }
}

impl Replication for Offstage {
    const KIND: DataKind = DataKind::Unit;
    type Sending = SentOnInsert;
}
