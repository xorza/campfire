use std::fmt::Debug;

use bevy_ecs::world::World;
use campfire_declarations::{CapabilitySet, Declarations, KindVisitor, ignored};
use campfire_sim::OwnResources;
use campfire_states::StateTypes;

use crate::release::Release;

/// The steps a match's modules run once every system is installed, as each module declares them,
/// in the order the modules install, gathered from the declarations alone, so a test's install of
/// a mode runs them as the build does.
#[derive(Debug, Default)]
pub(super) struct BuiltSteps(Vec<fn(&mut World)>);

impl BuiltSteps {
    /// The steps of the modules of a match of `set`.
    pub(super) fn of(set: CapabilitySet) -> Self {
        let mut steps = Self::default();
        Release::declare(set, &mut steps);
        steps
    }

    /// Runs each step on `world`, in order.
    pub(super) fn run(&self, world: &mut World) {
        for step in &self.0 {
            step(world);
        }
    }
}

impl StateTypes for BuiltSteps {
    ignored!(component, sim_component, derived, derived_sent, resource);
}

impl KindVisitor for BuiltSteps {
    ignored!(kind, state);
}

impl Declarations for BuiltSteps {
    fn built(&mut self, step: fn(&mut World)) {
        self.0.push(step);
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
        stages_run_if,
        server_part,
        part_with,
    );
}

impl OwnResources for BuiltSteps {
    ignored!(own);
}

#[cfg(test)]
mod tests {
    use std::ptr;

    use campfire_navigation::Navigation;
    use campfire_sim::Capability;

    use super::*;

    #[test]
    fn a_match_runs_navigations_load_of_its_map_alone_and_one_of_no_navigation_none() {
        let steps = BuiltSteps::of(Release::capabilities());
        assert_eq!(steps.0.len(), 1);
        let load_map: fn(&mut World) = Navigation::load_map;
        assert!(ptr::fn_addr_eq(steps.0[0], load_map));
        // The core alone, which no navigation holds.
        assert!(!CapabilitySet::CORE.contains(Capability::Navigation));
        assert!(BuiltSteps::of(CapabilitySet::CORE).0.is_empty());
    }
}
