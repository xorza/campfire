use std::any::Any;
use std::error::Error;
use std::fmt::Debug;
use std::sync::Arc;

use campfire_common::DeclaredName;
use campfire_declarations::{BookError, BookPlace, ListedSet, UnitTypeData};
use campfire_script::DataTable;
use campfire_sim::Capability;
use campfire_values::{NameKind, Number, PackageIndex};

use crate::action_kind::ActionKind;
use crate::amount::Amount;
use crate::dyn_eq::DynEq;
use crate::effect_names::EffectNames;
use crate::launch_id::LaunchId;
use crate::list_hook::ListHook;
use crate::listed_effect::applied_list::AppliedList;
use crate::listed_effect::effect_data::{EffectData, LaunchLists};
use crate::listed_effect::error::{EffectError, EffectRule};
use crate::listed_effect::listed_spec::ListedSpec;

pub(crate) mod applied_list;
pub(crate) mod effect_data;
pub(crate) mod effect_spec;
pub(crate) mod error;
pub(crate) mod listed_spec;

/// An effect of an action's list, as its data gives it, the type of the module that registers its
/// key: what the core reads of it to check its action, and its resolve. No type of the core lists
/// the effects (04-capabilities/actions.md, Each capability registers its effects).
pub trait ListedEffect: DynEq + Any + Debug + Send + Sync {
    /// The capability the mode declares for the effect to run; none for an effect of a module
    /// every match runs, the core's or the mode's.
    fn needs(&self) -> Option<Capability>;

    /// The numbers it gives, for the checks of its action's params.
    fn numbers(&self) -> Vec<&Number>;

    /// Its numbers that count milliseconds, which the load holds whole.
    fn durations(&self) -> Vec<&Number>;

    /// Its numbers that count whole things, as a resource's amount, which the load holds whole.
    fn counts(&self) -> Vec<&Number>;

    /// The modifier of its package it applies, if it applies one.
    fn modifier(&self) -> Option<&DeclaredName>;

    /// The effects of the lists it holds, which its launch runs or it queues as it applies, for
    /// the checks of its action's numbers and modifiers.
    fn held(&self) -> Vec<&EffectData>;

    /// Whether it applies at the point its list reached, in a list that reaches no unit.
    fn takes_point(&self) -> bool;

    /// Its own rules, as `cx` reads its action, the rules of the lists it holds among them.
    fn rule(&self, cx: &dyn EffectRuleCx) -> Result<(), BookError>;

    /// What it does, its names resolved as `cx` resolves them.
    fn resolve(&self, cx: &mut dyn EffectResolveCx) -> Result<Arc<dyn ListedSpec>, EffectError>;
}

impl PartialEq for dyn ListedEffect {
    fn eq(&self, other: &Self) -> bool {
        self.eq_dyn(other)
    }
}

impl Eq for dyn ListedEffect {}

/// The open set of the effects of actions' lists.
#[derive(Debug)]
pub struct ListedEffects;

impl ListedSet for ListedEffects {
    type Value = dyn ListedEffect;

    const TABLE: DataTable =
        DataTable::new("An effect of an action's `on_resolve`, `on_hit` or `on_end`");
}

/// What the rules of a listed effect read of its action and its list, which the rules of the
/// actions give.
pub trait EffectRuleCx {
    /// Whether the effect's list reaches a unit.
    fn reaches(&self) -> bool;

    /// The unit type `name` of the action's package, if it has one.
    fn package_type(&self, name: &DeclaredName) -> Option<&UnitTypeData>;

    /// The kind of the action `name` of the action's package, if it has one.
    fn package_action(&self, name: &DeclaredName) -> Option<ActionKind>;

    /// Whether `tag` is one only the engine gives.
    fn engine_tag(&self, tag: &DeclaredName) -> bool;

    /// The error of `rule`, which the effect breaks in its list.
    fn fail(&self, rule: EffectRule) -> BookError;

    /// The error of `name`, a name of kind `of` the match does not have.
    fn unknown(&self, of: NameKind, name: &DeclaredName) -> BookError;

    /// The place of the effect's action, for a rule of the effect's module.
    fn at(&self) -> RuleAt;

    /// The rules of `lists`, which the effect holds: its `on_hit` reaches a unit, and its
    /// `on_end` does not.
    fn lists(&self, lists: &LaunchLists) -> Result<(), BookError>;

    /// The rules of `effects`, a list the effect holds and queues as it applies, which reaches
    /// what the effect's own list reaches.
    fn applied(&self, effects: &[EffectData]) -> Result<(), BookError>;
}

/// The place of an action whose effect breaks a rule: its package and its entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleAt {
    pub(crate) package: PackageIndex,
    pub(crate) place: BookPlace,
}

impl RuleAt {
    /// The error of `problem`, a rule of the effect's module that the action breaks.
    pub fn broken<E: Error + Clone + PartialEq + Send + Sync + 'static>(
        self,
        problem: E,
    ) -> BookError {
        BookError::rule(self.package, self.place, problem)
    }
}

/// What the resolve of a listed effect reads: the names of its match, its list, and the book
/// its action's lists join, which the lists it holds join first.
pub trait EffectResolveCx {
    /// The match's ids of the names the effect gives.
    fn names(&self) -> EffectNames<'_>;

    /// The list the effect is of.
    fn list(&self) -> ListHook;

    /// The launch of `lists`, which join the book, each resolved as its action's lists are.
    fn launch(&mut self, lists: &LaunchLists) -> Result<LaunchId, EffectError>;

    /// `effects`, a list the effect holds and queues as it applies, resolved as the effect's own
    /// list is.
    fn applied(&mut self, effects: &[EffectData]) -> Result<AppliedList, EffectError>;
}

impl dyn EffectResolveCx + '_ {
    /// `number`, its param resolved.
    pub fn amount(&self, number: &Number) -> Result<Amount, EffectError> {
        Ok(Amount::of(number, self.names())?)
    }

    /// `number`, when the effect gives it, its param resolved.
    pub fn amount_if(&self, number: Option<&Number>) -> Result<Option<Amount>, EffectError> {
        number.map(|number| self.amount(number)).transpose()
    }

    /// The error of `rule`, which the effect breaks in its list.
    pub fn broken(&self, rule: EffectRule) -> EffectError {
        EffectError::Rule {
            list: self.list(),
            rule,
        }
    }
}
