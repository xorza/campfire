use std::fmt::Debug;

use campfire_declarations::{Declarations, KindVisitor, Listed, ListedSet, Section, ignored};
use campfire_script::{ApiBuilder, HookDecl, PlannedCapability, Status};
use campfire_sim::{Capability, OwnResources};
use campfire_states::StateTypes;

/// The consumer that binds each module's script API, of the module's capability: it reads the
/// modules and their APIs, and ignores every other declaration.
#[derive(Debug)]
pub(super) struct ApiBinder<'b, 'a>(pub(super) &'b mut ApiBuilder<'a>);

impl StateTypes for ApiBinder<'_, '_> {
    ignored!(component, sim_component, derived, derived_sent, resource);
}

impl KindVisitor for ApiBinder<'_, '_> {
    ignored!(kind, state);
}

impl Declarations for ApiBinder<'_, '_> {
    fn module(&mut self, capability: Option<Capability>) {
        self.0.module(capability);
    }

    fn section<S: Section>(&mut self) {
        if let Some(table) = S::TABLE.data_table() {
            self.0.key(table, S::KEY, S::STATUS);
        }
    }

    fn listed<L: Listed>(&mut self) {
        self.0.key(<L::Set as ListedSet>::TABLE, L::KEY, L::STATUS);
        L::api(self.0);
    }

    fn api(&mut self, register: fn(&mut ApiBuilder<'_>)) {
        register(self.0);
    }

    fn hook<H: HookDecl>(&mut self, status: Status) {
        self.0.hook::<H>(status);
    }

    fn plan_hook<H: HookDecl>(&mut self, planned: PlannedCapability) {
        self.0.plan_hook::<H>(planned);
    }

    ignored!(
        require,
        host,
        check,
        book,
        fact,
        names,
        extend,
        rule,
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

impl OwnResources for ApiBinder<'_, '_> {
    ignored!(own);
}
