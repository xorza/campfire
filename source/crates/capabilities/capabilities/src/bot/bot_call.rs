use std::sync::Arc;

use bevy_ecs::world::World;
use campfire_actions::{ActionBook, Aim};
use campfire_common::DeclaredName;
use campfire_mode::{InputData, ModeParam};
use campfire_script::{
    CallError, CallExtension, CallParams, CallStart, Commit, ParamScope, ScriptRole, ScriptValue,
};
use campfire_sim::StableId;
use campfire_values::{ActionId, Rank, ResourceId, Scalar};

use crate::bot::data_tree::DataTree;
use crate::order::directive::Directive;
use crate::order::named_refs::NamedRefs;

/// What a bot's think reads besides the match, and what it gives: the bot's own params, which lie
/// over the mode's, its data file, the match's actions, the trains and builds its units may
/// start, and the orders it gives, which its driver takes once the think returns
/// (04-capabilities/control.md, A bot orders by the order scripts' directives).
#[derive(Debug, Default)]
pub struct BotCall {
    /// Each param of the thinking bot, by name, which `ctx.params` reads as a script value.
    params: Arc<[(DeclaredName, ModeParam)]>,
    /// The thinking bot's data file, which `ctx.data` reads; none for a bot of none.
    data: Option<Arc<DataTree>>,
    /// The match's actions, whose costs `ctx.cost` reads.
    actions: ActionBook,
    /// `params` as script values, converted once for each set of params a think readies, as the
    /// mode's params are, so a read clones a value and converts none.
    values: Vec<(DeclaredName, ScriptValue)>,
    /// Each unit of the bot, by stable id, with each action of its slots it may start, the units
    /// rising.
    startable: Vec<(StableId, ActionId)>,
    /// The bot's units that stand idle, rising.
    idle: Vec<StableId>,
    /// Each unit of the bot whose action has begun, by stable id, with the action, the units
    /// rising.
    begun: Vec<(StableId, ActionId)>,
    orders: Vec<ThinkOrder>,
    inputs: Vec<ThinkInput>,
}

/// What a bot's think reads of its units that only the world's systems tell, which its driver
/// writes before the think: each unit, by stable id, with each action of its slots it may start,
/// the units rising, the units that stand idle, rising, and each unit whose action has begun, with
/// the action, the units rising (03-game-scripting.md, A bot reads what its units may start;
/// 04-capabilities/control.md, A bot gathers).
#[derive(Debug)]
pub struct BotFacts<'a> {
    pub startable: &'a mut Vec<(StableId, ActionId)>,
    pub idle: &'a mut Vec<StableId>,
    pub begun: &'a mut Vec<(StableId, ActionId)>,
}

/// A mode input a bot's think sends, as a player sends one: the input's name, as the mode declares
/// it, and its value, which the driver checks against the mode's declaration as it checks an order
/// script's input (03-game-scripting.md, Bots send inputs).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThinkInput {
    pub name: DeclaredName,
    pub value: InputData,
}

/// An order a bot's think gives: the units it names, by stable id, and the directive, in the
/// order scripts' names, which the driver resolves as it resolves an order script's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThinkOrder {
    pub units: Vec<StableId>,
    pub directive: Directive<NamedRefs>,
}

impl BotCall {
    /// Readies it for the think of a bot of `params` and `data`, each shared, in a match of
    /// `actions`: the params converted into script values once, when they are not the params of
    /// the last think.
    pub fn ready(
        &mut self,
        params: &Arc<[(DeclaredName, ModeParam)]>,
        data: Option<&Arc<DataTree>>,
        actions: &ActionBook,
    ) {
        self.data = data.cloned();
        self.actions.clone_from(actions);
        if Arc::ptr_eq(&self.params, params) && self.values.len() == params.len() {
            return;
        }
        self.params = Arc::clone(params);
        self.values.clear();
        let values = params
            .iter()
            .map(|(name, value)| (name.clone(), value.to_value()));
        self.values.extend(values);
    }

    /// Its facts, for the driver to write before the think, its units rising.
    pub const fn facts_mut(&mut self) -> BotFacts<'_> {
        BotFacts {
            startable: &mut self.startable,
            idle: &mut self.idle,
            begun: &mut self.begun,
        }
    }

    /// The thinking bot's data file, none for a bot of none.
    pub(crate) const fn data(&self) -> Option<&Arc<DataTree>> {
        self.data.as_ref()
    }

    /// What the first action named `action`, of any package, costs at its first rank of
    /// `resource`, 0 when it costs none of it; `None` when no package names such an action.
    pub(crate) fn cost(&self, action: &str, resource: ResourceId) -> Option<i64> {
        let &id = self.actions.actions_named(action).first()?;
        let costs = (self.actions.get(id))
            .expect("a named action is in the book")
            .resource_cost(Rank::FIRST);
        let cost = costs.iter().find(|cost| cost.resource == resource);
        Some(cost.map_or(0, |cost| cost.amount))
    }

    /// What the first action named `action`, of any package, aims at: `None` when no package names
    /// such an action.
    pub(crate) fn aim(&self, action: &str) -> Option<&Aim> {
        let &id = self.actions.actions_named(action).first()?;
        Some(
            &(self.actions.get(id))
                .expect("a named action is in the book")
                .aim,
        )
    }

    /// Whether the unit `id` stood idle as the think began.
    pub(crate) fn idle(&self, id: StableId) -> bool {
        self.idle.binary_search(&id).is_ok()
    }

    /// The action the unit `id` had begun as the think began, none for none.
    pub(crate) fn begun(&self, id: StableId) -> Option<ActionId> {
        let at = self
            .begun
            .binary_search_by_key(&id, |&(unit, _)| unit)
            .ok()?;
        Some(self.begun[at].1)
    }

    /// The actions the unit `id` may start, as its think began.
    pub(crate) fn startable(&self, id: StableId) -> impl Iterator<Item = ActionId> + '_ {
        let from = self.startable.partition_point(|&(unit, _)| unit < id);
        let held = self.startable[from..].iter();
        held.take_while(move |&&(unit, _)| unit == id)
            .map(|&(_, action)| action)
    }

    /// Moves the orders the last think gave into `out`, in the order it gave them.
    pub fn take_orders(&mut self, out: &mut Vec<ThinkOrder>) {
        out.append(&mut self.orders);
    }

    /// Queues `order`, which the driver takes once the think returns.
    pub(crate) fn give(&mut self, order: ThinkOrder) {
        self.orders.push(order);
    }

    /// Moves the mode inputs the last think sent into `out`, in the order it sent them.
    pub fn take_inputs(&mut self, out: &mut Vec<ThinkInput>) {
        out.append(&mut self.inputs);
    }

    /// Queues `input`, which the driver takes once the think returns.
    pub(crate) fn send(&mut self, input: ThinkInput) {
        self.inputs.push(input);
    }
}

impl CallExtension for BotCall {
    /// After: a bot's think applies nothing, so nothing commits.
    const COMMITS: Commit = Commit::AfterEffects;

    fn begin_batch(&mut self, _: &World) {}

    /// A bot's think starts with no order given and no input sent.
    fn begin(&mut self, _: &World, start: &CallStart) -> Result<(), CallError> {
        if start.role == ScriptRole::Bot {
            self.orders.clear();
            self.inputs.clear();
        }
        Ok(())
    }

    fn commit(&mut self, _: &mut World) {}
}

impl CallParams for BotCall {
    const SCOPE: ParamScope = ParamScope::Bot;

    fn param(&self, name: &str) -> Option<ScriptValue> {
        let held = self.values.iter().find(|(held, _)| held.as_str() == name);
        held.map(|(_, value)| value.clone())
    }

    /// None: no effect list numbers a bot's param by its place.
    fn param_at(&self, _: usize) -> Option<Scalar> {
        None
    }
}
