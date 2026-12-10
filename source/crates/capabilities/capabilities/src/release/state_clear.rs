use std::any::type_name;

use bevy_ecs::component::Component;
use bevy_ecs::message::Messages;
use bevy_ecs::world::World;
use campfire_declarations::{Cache, Declarations, KindVisitor, Report, Role, Scratch, ignored};
use campfire_sim::{OwnResources, Removed};
use campfire_states::StateTypes;

/// The consumer that clears a match's derived state for a load in place, its sim entities
/// despawned (08-sessions.md, A load goes back in place): each cache clears as it says, each
/// report goes back to its install's, and each removal the despawn recorded goes. A due index
/// builds again as the restore rewrites the state, a scratch is clear between ticks, and the
/// books, the facts and what the load put in are the packages', which a load keeps.
#[derive(Debug)]
pub(super) struct StateClear<'a> {
    pub(super) world: &'a mut World,
    pub(super) role: Role,
}

impl StateTypes for StateClear<'_> {
    ignored!(component, sim_component, derived, derived_sent, resource);
}

impl KindVisitor for StateClear<'_> {
    ignored!(kind, state);
}

impl Declarations for StateClear<'_> {
    /// A scratch is clear between the ticks of a running match already, as its audit holds.
    fn scratch<R: Scratch>(&mut self) {
        debug_assert!(
            self.world.get_resource::<R>().is_none_or(Scratch::is_clear),
            "{} is clear between ticks",
            type_name::<R>()
        );
    }

    fn cache<R: Cache>(&mut self) {
        if let Some(mut cache) = self.world.get_resource_mut::<R>() {
            cache.clear();
        }
    }

    /// A report goes back to what the install put in, as the old match's record is of no tick
    /// the loaded one runs.
    fn report<R: Report>(&mut self) {
        if self.world.remove_resource::<R>().is_some()
            && let Some(report) = R::installed(&self.role)
        {
            self.world.insert_resource(report);
        }
    }

    /// The removals the despawn of the old units recorded name no unit of the loaded match.
    fn removals<C: Component>(&mut self) {
        if let Some(mut removed) = self.world.get_resource_mut::<Messages<Removed<C>>>() {
            removed.clear();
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
        timed,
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
        one_shot,
        on_insert,
        non_send,
        loaded,
        package_data,
        stages_run_if,
        server_part,
        part_with,
    );
}

impl OwnResources for StateClear<'_> {
    ignored!(own);
}
