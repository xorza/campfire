use bevy_app::App;
use bevy_ecs::prelude::*;
use campfire_net_frame_interpolation::RuleFilter;
use campfire_net_replication::HistoryComponent;
use campfire_net_replication::ReplicationKind;
use campfire_net_replication::{ComponentTable, ComponentTypeId, RuleInstalls};

use crate::interpolation_registry::member_mode::{HistoryFns, MemberMode};
use crate::interpolation_registry::registered_rule::{
    InterpolationRuleId, RegisteredRule, RuleMember,
};

pub(crate) mod member_mode;
pub(crate) mod registered_rule;

/// The interpolation rules and what each component interpolates with, which the registration
/// APIs, [`InterpolationRegistrationExt::interpolate`](crate::InterpolationRegistrationExt) and
/// [`AppInterpolationExt`](crate::AppInterpolationExt), fill and `InterpolationRegistryPlugin`
/// seals as the app finishes its plugins.
#[derive(Resource, Debug, Default)]
pub struct InterpolationRegistry {
    /// Every built rule in registration order: an [`InterpolationRuleId`] is its index here.
    rules: Vec<RegisteredRule>,
    /// The rules by descending priority, the first registered first among equals, as Replicon
    /// breaks its ties: the order the holders resolve an archetype in, kept as each rule comes.
    by_priority: Vec<InterpolationRuleId>,
    /// The rules registered so far, built by [`finish`] once every member's mode is known, and
    /// the seal after which a rule would install no system.
    installs: RuleInstalls,
    /// What the registry holds of each component.
    components: ComponentTable<ComponentEntry>,
    /// Whether the app runs the delayed pipeline, a client's, as [`finish`] was told: a rule
    /// installs its systems only there, as the rules of a shared protocol register on both
    /// sides.
    runs_pipeline: bool,
}

/// What the registry holds of one component.
#[derive(Debug, Default)]
struct ComponentEntry {
    /// How its confirmed history is written, as its registration recorded it.
    mode: Option<MemberMode>,
    /// How its installed confirmed history system takes its replication.
    history_system: Option<ReplicationKind>,
    /// Whether its receive fns are set under the interpolation markers.
    marker_fns: bool,
}

/// The priority of a rule of one component, unless it gives its own.
pub(crate) const SINGLE_COMPONENT_RULE_PRIORITY: usize = 1;
/// The priority of a component's default rule, its `.interpolate`: the lowest, below every rule
/// registered beside it.
pub(crate) const DEFAULT_RULE_PRIORITY: usize = 0;

/// The app's interpolation registry, created by its first registration, which must come before
/// the app finishes its plugins.
pub(crate) fn open(app: &mut App) -> Mut<'_, InterpolationRegistry> {
    let registry = app
        .world_mut()
        .get_resource_or_init::<InterpolationRegistry>();
    registry.installs.assert_open(InterpolationRegistry::NAME);
    registry
}

/// Builds every registered rule, now that each member's mode is known, with its systems where
/// the app `runs_pipeline`, the delayed one, and seals the registry:
/// `InterpolationRegistryPlugin::finish`.
pub(crate) fn finish(app: &mut App, runs_pipeline: bool) {
    let mut registry = open(app);
    registry.runs_pipeline = runs_pipeline;
    let pending = registry.installs.take();
    pending.run(app);
    let mut registry = app.world_mut().resource_mut::<InterpolationRegistry>();
    registry.installs.seal(InterpolationRegistry::NAME);
}

impl InterpolationRegistry {
    const NAME: &'static str = "interpolation registry";

    /// Queues `rule` for [`finish`].
    pub(crate) fn defer(&mut self, rule: impl FnOnce(&mut App) + Send + Sync + 'static) {
        self.installs.defer(Self::NAME, rule);
    }

    /// Records how `C`'s confirmed history is written.
    ///
    /// # Panics
    ///
    /// When `C` recorded the other mode: one component interpolates one way.
    pub(crate) fn record_member<C: HistoryComponent>(&mut self, mode: MemberMode) {
        let previous = self
            .component_mut(ComponentTypeId::of::<C>())
            .mode
            .replace(mode);
        assert!(
            previous.is_none_or(|previous| previous.replication() == mode.replication()),
            "{} registers for interpolation in two modes",
            core::any::type_name::<C>()
        );
    }

    /// Whether the app runs the delayed pipeline, as [`finish`] was told.
    pub(crate) fn runs_pipeline(app: &App) -> bool {
        app.world().resource::<Self>().runs_pipeline
    }

    /// The mode `type_id` recorded, if it did.
    pub(crate) fn member_mode(&self, type_id: ComponentTypeId) -> Option<MemberMode> {
        self.components.get(type_id)?.mode
    }

    /// Builds the member of `C` of a rule that `holds_history` or not, whose confirmed history
    /// is then written as the mode it recorded says, its receive fns set under the interpolation
    /// markers, once for the component.
    ///
    /// # Panics
    ///
    /// When the rule holds the history of a component no network replicates, or of one that
    /// recorded no mode, which its caller records first.
    pub(crate) fn build_member<C: HistoryComponent>(
        app: &mut App,
        holds_history: bool,
    ) -> RuleMember {
        let history = holds_history.then(|| Self::member_history::<C>(app));
        RuleMember::of::<C>(app.world_mut(), history)
    }

    fn member_history<C: HistoryComponent>(app: &mut App) -> HistoryFns {
        let type_id = ComponentTypeId::of::<C>();
        let mut registry = app.world_mut().resource_mut::<Self>();
        let fns = match registry.member_mode(type_id) {
            Some(MemberMode::Replicated(fns)) => fns,
            Some(MemberMode::Local) => panic!(
                "an interpolation rule holds the history of {}, which no network replicates",
                core::any::type_name::<C>()
            ),
            None => panic!(
                "the mode of {} is recorded before a rule that holds its history is built",
                core::any::type_name::<C>()
            ),
        };
        let set = core::mem::replace(&mut registry.component_mut(type_id).marker_fns, true);
        if !set {
            (fns.register_markers)(app);
        }
        fns
    }

    /// Adds the rule of `members` on the archetypes `filter` matches, and installs the systems
    /// that maintain its members' histories where the app runs the delayed pipeline, once for
    /// each component.
    ///
    /// # Panics
    ///
    /// When two of `members` are one component, or a member's history is maintained in the
    /// other mode already: one component's confirmed history is written one way, by one system,
    /// whichever rule holds it.
    pub(crate) fn build_rule(
        app: &mut App,
        members: Vec<RuleMember>,
        filter: RuleFilter,
        priority: usize,
    ) -> InterpolationRuleId {
        let runs_pipeline = Self::runs_pipeline(app);
        for member in &members {
            let Some(history) = member.history else {
                continue;
            };
            let mut registry = app.world_mut().resource_mut::<Self>();
            let entry = registry.component_mut(member.type_id);
            let installed = entry.history_system.replace(history.replication);
            assert!(
                installed.is_none_or(|installed| installed == history.replication),
                "a component's confirmed history is maintained in one mode"
            );
            if installed.is_none() && runs_pipeline {
                (history.install_history)(app);
            }
        }
        let rule = RegisteredRule {
            members,
            priority,
            filter,
        };
        app.world_mut().resource_mut::<Self>().insert_rule(rule)
    }

    /// The entry of `type_id`, which goes in if it is not there.
    fn component_mut(&mut self, type_id: ComponentTypeId) -> &mut ComponentEntry {
        self.components.entry(type_id, ComponentEntry::default)
    }

    /// A rule by ID.
    ///
    /// # Panics
    ///
    /// When this registry did not make `rule_id`.
    pub(crate) fn rule(&self, rule_id: InterpolationRuleId) -> &RegisteredRule {
        &self.rules[rule_id.0]
    }

    /// Each rule with its id, by descending priority, the first registered first among equals.
    pub(crate) fn by_priority(
        &self,
    ) -> impl Iterator<Item = (InterpolationRuleId, &RegisteredRule)> {
        self.by_priority.iter().map(|&id| (id, &self.rules[id.0]))
    }

    pub(crate) fn insert_rule(&mut self, rule: RegisteredRule) -> InterpolationRuleId {
        self.installs.assert_open(Self::NAME);
        for (index, member) in rule.members.iter().enumerate() {
            assert!(
                !rule.members[..index]
                    .iter()
                    .any(|previous| previous.type_id == member.type_id),
                "interpolation bundle rules cannot contain duplicate component types"
            );
        }
        let rule_id = InterpolationRuleId(self.rules.len());
        // After each rule of its priority or a higher, which came before it.
        let at = self
            .by_priority
            .partition_point(|held| self.rules[held.0].priority >= rule.priority);
        self.by_priority.insert(at, rule_id);
        self.rules.push(rule);
        rule_id
    }

    /// Returns `true` if any interpolation rule covers component `C`.
    pub fn is_interpolated<C: Component>(&self) -> bool {
        let type_id = ComponentTypeId::of::<C>();
        self.rules
            .iter()
            .any(|rule| rule.member_types().any(|member| member == type_id))
    }
}

#[cfg(test)]
mod tests;
