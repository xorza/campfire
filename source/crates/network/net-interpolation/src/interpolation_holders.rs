//! Where each delayed interpolation rule works, as the registry's rules resolve each interpolated
//! archetype.
use bevy_ecs::archetype::{Archetype, Archetypes};
use bevy_ecs::component::{ComponentId, Components};
use bevy_ecs::prelude::*;
use bevy_platform::collections::HashMap;
use campfire_net_frame_interpolation::{ArchetypeSet, NewArchetypes, RuleSets};
use campfire_net_replication::ComponentTypeId;
use campfire_net_replication::Interpolated;

use crate::interpolation_registry::InterpolationRegistry;
use crate::interpolation_registry::registered_rule::InterpolationRuleId;

/// The work one interpolation rule takes on an archetype, each of two jobs resolved on its own:
/// a rule that wins one claims every member of it for that job, whether or not it holds the
/// job's fns, so no rule of a lower priority does it in its place.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub(crate) struct ResolvedRule {
    pub(crate) rule_id: InterpolationRuleId,
    /// Whether its members' histories are its to keep, and with them the delayed presence of
    /// their live components.
    pub(crate) holds_history: bool,
    /// Whether the live members are its to write.
    pub(crate) holds_apply: bool,
}

/// Where each delayed interpolation rule works, on the archetypes that hold `Interpolated`: each
/// typed system reads the sets of its own rule or component. The delayed pipeline's plugin puts
/// it in, so its presence says that the app runs the pipeline.
#[derive(Resource, Debug)]
pub(crate) struct InterpolationHolders {
    marker_component_id: ComponentId,
    new: NewArchetypes,
    /// By rule: the archetypes whose apply the rule holds.
    apply: RuleSets,
    /// By component: the archetypes where the rule that holds its history maintains it.
    history: HashMap<ComponentTypeId, ArchetypeSet>,
    /// The members a rule claimed for each job on the archetype being resolved, and the rules
    /// that took one, kept between archetypes for their capacity.
    history_claimed: Vec<ComponentTypeId>,
    apply_claimed: Vec<ComponentTypeId>,
    resolved: Vec<ResolvedRule>,
}

impl FromWorld for InterpolationHolders {
    fn from_world(world: &mut World) -> Self {
        Self {
            marker_component_id: world.register_component::<Interpolated>(),
            new: NewArchetypes::default(),
            apply: RuleSets::default(),
            history: HashMap::default(),
            history_claimed: Vec::new(),
            apply_claimed: Vec::new(),
            resolved: Vec::new(),
        }
    }
}

impl InterpolationHolders {
    /// The archetypes whose apply `rule` holds.
    pub(crate) fn apply(&self, rule: InterpolationRuleId) -> &ArchetypeSet {
        self.apply.of(rule.0)
    }

    /// The archetypes where `type_id`'s history is maintained.
    pub(crate) fn history(&self, type_id: ComponentTypeId) -> &ArchetypeSet {
        self.history.get(&type_id).unwrap_or(ArchetypeSet::EMPTY)
    }

    /// Resolves the interpolated archetypes made since the last refresh, before each stage of
    /// the delayed pipeline.
    pub(crate) fn refresh(
        mut holders: ResMut<'_, Self>,
        archetypes: &Archetypes,
        components: &Components,
        registry: Res<'_, InterpolationRegistry>,
    ) {
        let holders = &mut *holders;
        let marker = holders.marker_component_id;
        for archetype in holders.new.take(archetypes) {
            if !archetype.contains(marker) {
                continue;
            }
            holders.resolve(&registry, components, archetype);
            let id = archetype.id();
            for resolved in &holders.resolved {
                if resolved.holds_apply {
                    holders.apply.insert(resolved.rule_id.0, id);
                }
                if !resolved.holds_history {
                    continue;
                }
                let members = &registry.rule(resolved.rule_id).members;
                for member in members.iter().filter(|member| member.history.is_some()) {
                    holders
                        .history
                        .entry(member.type_id)
                        .or_default()
                        .insert(id);
                }
            }
        }
    }

    /// Resolves the rules of `registry` on `archetype`, into the rules that take a job there.
    ///
    /// The rules that match go by descending priority, then by registration order, and history
    /// and apply are resolved independently, with separate sets of claimed members:
    ///
    /// - For history, a member is available when either its live component or its confirmed
    ///   history is present.
    /// - For apply, a member is available only when its live component is present. History
    ///   presence does not affect apply selection.
    /// - A winning rule claims all of its members for that job. A later rule cannot reuse any of
    ///   them for the same job.
    ///
    /// The jobs must be independent because history maintenance controls delayed component
    /// presence. If replication has received `B` into `History<B>` but the interpolation
    /// timeline has not reached B's insertion tick, the entity has `(A, History<A>,
    /// History<B>)`. The bundle cannot apply without live `B`, but it must still win history so
    /// its history systems continue running and eventually insert live `B`. Meanwhile, the
    /// standalone `A` rule can keep interpolating live `A`.
    ///
    /// For example, consider a higher-priority `(A, B)` rule and a lower-priority `A` rule, both
    /// registered with `InterpolationRule::with`:
    ///
    /// - With `(A, B, History<A>)`, both live members exist. The bundle wins both jobs even
    ///   though `History<B>` is missing. Missing history does not make the resolver fall back to
    ///   `A`; the bundle's history system will normally create `History<B>`.
    /// - With `(A, History<A>, History<B>)`, live `B` is absent during delayed insertion or
    ///   after delayed removal. The bundle wins history because both members have a history
    ///   representation, but it cannot win apply. The `A` rule therefore applies live `A` while
    ///   the bundle maintains both histories.
    /// - With `(A, History<A>)`, neither live `B` nor `History<B>` exists. The bundle is
    ///   unavailable for both jobs, so the `A` rule wins both.
    ///
    /// History preparation runs before interpolation application. If creating a missing history
    /// inserts or removes a live component, the apply phase resolves the resulting archetype
    /// before choosing its apply rule.
    pub(crate) fn resolve(
        &mut self,
        registry: &InterpolationRegistry,
        components: &Components,
        archetype: &Archetype,
    ) -> &[ResolvedRule] {
        let Self {
            history_claimed,
            apply_claimed,
            resolved,
            ..
        } = self;
        history_claimed.clear();
        apply_claimed.clear();
        resolved.clear();
        for (rule_id, rule) in registry.by_priority() {
            if !rule.filter.matches(components, archetype) {
                continue;
            }
            let free = |claimed: &[ComponentTypeId]| {
                !rule.member_types().any(|member| claimed.contains(&member))
            };
            let holds_history = rule.members.iter().all(|member| {
                archetype.contains(member.live_component_id)
                    || archetype.contains(member.confirmed_history_component_id)
            }) && free(history_claimed);
            let holds_apply = rule
                .members
                .iter()
                .all(|member| archetype.contains(member.live_component_id))
                && free(apply_claimed);
            if holds_history {
                history_claimed.extend(rule.member_types());
            }
            if holds_apply {
                apply_claimed.extend(rule.member_types());
            }
            if holds_history || holds_apply {
                resolved.push(ResolvedRule {
                    rule_id,
                    holds_history,
                    holds_apply,
                });
            }
        }
        resolved
    }
}
