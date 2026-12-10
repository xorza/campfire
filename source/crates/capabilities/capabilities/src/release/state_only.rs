use std::fmt::Debug;

use bevy_ecs::component::{Component, Mutable};
use campfire_declarations::{Declarations, KindVisitor, ignored};
use campfire_sim::{OwnResources, SimResource};
use campfire_states::{Replication, StateTypes};

/// A consumer of the state types alone, as the network layer reads them: it passes each state
/// type to `T`, and ignores every other declaration.
#[derive(Debug)]
pub(super) struct StateOnly<'a, T>(pub(super) &'a mut T);

impl<T: StateTypes> StateTypes for StateOnly<'_, T> {
    fn component<C: Replication>(&mut self) {
        self.0.component::<C>();
    }

    fn derived<C: Component>(&mut self) {
        self.0.derived::<C>();
    }

    fn derived_sent<C: Replication + Component<Mutability = Mutable>>(&mut self) {
        self.0.derived_sent::<C>();
    }

    fn resource<R: SimResource + Default>(&mut self) {
        self.0.resource::<R>();
    }

    fn sim_component<C: Replication>(&mut self) {
        self.0.sim_component::<C>();
    }
}

impl<T> KindVisitor for StateOnly<'_, T> {
    ignored!(kind, state);
}

impl<T: StateTypes> Declarations for StateOnly<'_, T> {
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
        server_part,
        part_with,
    );
}

impl<T: StateTypes> OwnResources for StateOnly<'_, T> {
    ignored!(own);
}
