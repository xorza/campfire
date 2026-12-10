use std::fmt::Debug;

use bevy_ecs::component::Component;
use campfire_declarations::{Declarations, EntityKind, KindVisitor, ignored};
use campfire_sim::OwnResources;
use campfire_states::StateTypes;

/// A consumer of the kinds of entity alone, as the network layer reads them: it passes each kind
/// to `V`, and ignores every other declaration.
#[derive(Debug)]
pub(super) struct KindsOnly<'a, V>(pub(super) &'a mut V);

impl<V> StateTypes for KindsOnly<'_, V> {
    ignored!(component, sim_component, derived, derived_sent, resource);
}

impl<V: KindVisitor> KindVisitor for KindsOnly<'_, V> {
    fn kind<K: EntityKind>(&mut self) {
        self.0.kind::<K>();
    }

    fn state<K: EntityKind, S: Component>(&mut self) {
        self.0.state::<K, S>();
    }
}

impl<V: KindVisitor> Declarations for KindsOnly<'_, V> {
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

impl<V: KindVisitor> OwnResources for KindsOnly<'_, V> {
    ignored!(own);
}
