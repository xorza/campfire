use bevy_ecs::component::Component;
use bevy_ecs::lifecycle::Add;
use bevy_ecs::observer::On;
use bevy_ecs::query::{Allow, Has};
use bevy_ecs::system::{Commands, Query};
use bevy_ecs::world::World;
use campfire_declarations::{Declarations, KindVisitor, ignored};
use campfire_sim::{OwnResources, Unpredicted};
use campfire_states::StateTypes;

use crate::release::client_holds::ClientHolds;

/// The walk of a match's lists that gives a predicting test client what replication brings the
/// units it predicts of the server's own parts, as their owner's client receives them, which a
/// client's spawn does not give (02-engine-core.md, The test client holds what a
/// networked client holds).
#[derive(Debug)]
pub(super) struct PredictedParts<'a> {
    pub(super) world: &'a mut World,
    pub(super) holds: &'a ClientHolds,
}

impl StateTypes for PredictedParts<'_> {
    ignored!(component, sim_component, derived, derived_sent, resource);
}

impl KindVisitor for PredictedParts<'_> {
    ignored!(kind, state);
}

impl Declarations for PredictedParts<'_> {
    /// Registers, for a part a predicted unit's client receives, the insert its replication
    /// brings: the part's default on each unit of the host `H` that its client predicts.
    fn server_part<H: Component, C: Component + Default>(&mut self) {
        let id = self.world.register_component::<C>();
        let received = self
            .holds
            .get(id)
            .is_some_and(|(_, held)| held.reaches(true));
        if received {
            self.world.add_observer(
                |added: On<'_, '_, Add<H>>,
                 mut commands: Commands<'_, '_>,
                 units: Query<'_, '_, (Has<Unpredicted>, Has<C>), Allow<Unpredicted>>| {
                    if units.get(added.entity) == Ok((false, false)) {
                        commands.entity(added.entity).insert(C::default());
                    }
                },
            );
        }
    }

    ignored!(
        module,
        require,
        host,
        check,
        book,
        fact,
        names,
        extend,
        rule,
        section,
        listed,
        sets,
        scratch,
        cache,
        timed,
        report,
        mode_events,
        calls,
        callback,
        column,
        call_extension,
        call_params,
        part,
        engine_tags,
        api,
        hook,
        plan_hook,
        observer,
        removals,
        one_shot,
        on_insert,
        non_send,
        loaded,
        package_data,
        stages_run_if,
        part_with,
    );
}

impl OwnResources for PredictedParts<'_> {
    ignored!(own);
}
