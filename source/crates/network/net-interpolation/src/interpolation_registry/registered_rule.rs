use bevy_ecs::component::ComponentId;
use bevy_ecs::world::World;
use campfire_net_frame_interpolation::RuleFilter;
use campfire_net_replication::ComponentTypeId;
use campfire_net_replication::ConfirmedHistory;
use campfire_net_replication::HistoryComponent;

use crate::interpolation_registry::member_mode::HistoryFns;

/// The id of a built rule: its place among the registry's rules, in registration order.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash)]
pub(crate) struct InterpolationRuleId(pub(crate) usize);

/// One interpolation rule, as the holders resolve it against each archetype: its typed systems
/// were installed when it was built.
#[derive(Debug)]
pub(crate) struct RegisteredRule {
    /// The components the rule holds, with the history it keeps of each: more than one for a
    /// bundle's.
    pub(crate) members: Vec<RuleMember>,
    /// A rule of a higher priority is resolved before one of a lower.
    pub(crate) priority: usize,
    pub(crate) filter: RuleFilter,
}

impl RegisteredRule {
    pub(crate) fn member_types(&self) -> impl Iterator<Item = ComponentTypeId> + '_ {
        self.members.iter().map(|member| member.type_id)
    }
}

/// One component an interpolation rule holds, with what the rule keeps its history by: each rule
/// carries what its members' histories need beside what it writes them with.
#[derive(Debug, Clone, Copy)]
pub(crate) struct RuleMember {
    /// By which no two rules claim one member for one job.
    pub(crate) type_id: ComponentTypeId,
    /// The components whose presence makes the member available: every member holds both ids,
    /// a disabled rule's too, for the match of an archetype.
    pub(crate) live_component_id: ComponentId,
    pub(crate) confirmed_history_component_id: ComponentId,
    /// How its confirmed history is written, when the rule holds it.
    pub(crate) history: Option<HistoryFns>,
}

impl RuleMember {
    /// The member of `C`, its ids registered in `world`, whose confirmed history `history`
    /// writes when the rule holds it.
    pub(crate) fn of<C: HistoryComponent>(world: &mut World, history: Option<HistoryFns>) -> Self {
        Self {
            type_id: ComponentTypeId::of::<C>(),
            live_component_id: world.register_component::<C>(),
            confirmed_history_component_id: world.register_component::<ConfirmedHistory<C>>(),
            history,
        }
    }
}
