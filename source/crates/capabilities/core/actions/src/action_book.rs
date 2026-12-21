use std::ops::Range;
use std::slice;
use std::sync::Arc;

use bevy_ecs::resource::Resource;
use campfire_declarations::Book;
use campfire_script::{ScriptId, ScriptRole};
use campfire_units::ScriptBook;
use campfire_values::{ActionId, NameId, Names, PackageIndex, Rank};

use crate::action::Action;
use crate::action_data::ActionData;
use crate::action_parts::ActionParts;

/// The actions a match loaded, times in ticks and scripts compiled. Package data, not state: a
/// restore loads it from the packages, as a new match does. A clone shares the actions, as the
/// script view reads them; `ActionBookBuilder` loads it.
#[derive(Resource, Debug, Clone, Default)]
#[component(immutable)]
pub struct ActionBook(Arc<ActionTable>);

/// What one load made of its actions, which a book and its clones share.
#[derive(Debug, Clone, Default)]
struct ActionTable {
    actions: Box<[Action]>,
    /// Each action's name in its package, which the match's names share.
    names: Arc<Names<ActionId>>,
    /// Each name an action has, by name, with its run of `named_ids`.
    named: Box<[NamedRun]>,
    /// The actions of each name, in every package that names one so, by name, then by id.
    named_ids: Box<[ActionId]>,
}

/// The actions of one name, among every package's: their run of the table's `named_ids`.
#[derive(Debug, Clone)]
struct NamedRun {
    name: Box<str>,
    ids: ActionsNamed,
}

/// The actions of one name in every package that names one so, as an `ActionBook` holds them:
/// their run of its ids by name, which `ActionBook::actions` gives, so a holder keeps no copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActionsNamed {
    start: u32,
    end: u32,
}

impl ActionsNamed {
    /// The run of no action, of a name no package gives one.
    const NONE: Self = Self { start: 0, end: 0 };

    /// Whether no package names an action so.
    pub const fn is_empty(self) -> bool {
        self.start == self.end
    }

    fn range(self) -> Range<usize> {
        let at = |place: u32| usize::try_from(place).expect("a u32 fits usize");
        at(self.start)..at(self.end)
    }
}

/// An `ActionBook` as the load fills it, action by action, each action's name in its package
/// held from the start, as an effect list resolves an action it names before that loads.
#[derive(Debug, Default)]
pub(crate) struct ActionBookBuilder {
    actions: Vec<Action>,
    names: Arc<Names<ActionId>>,
}

/// An action of a package to load: its package, its name there, its data, its compiled script
/// exactly when its data names one, and its parts resolved against the match.
#[derive(Debug)]
pub struct PackageAction<'d> {
    pub package: PackageIndex,
    pub name: &'d str,
    pub data: &'d ActionData,
    pub script: Option<ScriptId>,
    pub parts: ActionParts,
}

impl ActionBookBuilder {
    /// The builder of the actions `names` names, by their ids, none loaded yet.
    pub(crate) const fn named(names: Arc<Names<ActionId>>) -> Self {
        Self {
            actions: Vec::new(),
            names,
        }
    }

    /// Loads `action`, whose parts the load resolved, as the next action of the book, of the id
    /// its name has: its hooks those `scripts` defines for its script, which its data names
    /// exactly when it has one.
    pub(crate) fn load(&mut self, scripts: &ScriptBook, action: PackageAction<'_>) -> ActionId {
        let PackageAction {
            package,
            name,
            data,
            script,
            parts,
        } = action;
        let ActionParts {
            passive,
            hold,
            aim,
            when,
            ranks,
            delivery,
            pays,
            cooldown_of,
        } = parts;
        assert_eq!(
            data.keys.script.is_some(),
            script.is_some(),
            "an action has a script exactly when its data names one"
        );
        let hooks = scripts.defines(script, ScriptRole::Action);
        let id = self.names.named((package, name));
        let id = id.expect("the builder names each action it loads");
        assert_eq!(
            id.index(),
            self.actions.len(),
            "actions load in the order of their ids"
        );
        self.actions.push(Action {
            package,
            kind: data.kind(),
            passive,
            hold,
            aim,
            when,
            ranks: ranks.values,
            resource_costs: ranks.resource_costs.into_boxed_slice(),
            script,
            hooks,
            delivery,
            pays,
            cooldown: data.keys.cooldown(cooldown_of.unwrap_or(id)),
        });
        id
    }

    /// The book of the actions loaded.
    pub(crate) fn build(self) -> ActionBook {
        let mut named: Vec<(&str, ActionId)> =
            self.names.iter().map(|(id, name)| (name, id)).collect();
        named.sort_unstable();
        let named_ids = named.iter().map(|&(_, id)| id).collect();
        let mut end = 0;
        let named = named
            .chunk_by(|a, b| a.0 == b.0)
            .map(|run| {
                let start = end;
                end += u32::try_from(run.len()).expect("a book's actions count in u32");
                NamedRun {
                    name: run[0].0.into(),
                    ids: ActionsNamed { start, end },
                }
            })
            .collect();
        ActionBook(Arc::new(ActionTable {
            actions: self.actions.into_boxed_slice(),
            names: self.names,
            named,
            named_ids,
        }))
    }
}

impl ActionBook {
    /// Whether `other` is this book as one load made it, not a book of another load: the actions
    /// a row filled from it holds.
    pub(crate) fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    /// Each action's name in its package.
    pub fn names(&self) -> &Arc<Names<ActionId>> {
        &self.0.names
    }

    /// The actions named `name` in every package that names one so; empty for a name no
    /// package gives an action.
    pub fn actions_named(&self, name: &str) -> ActionsNamed {
        let named = &self.0.named;
        let found = named.binary_search_by(|named| (*named.name).cmp(name));
        found.map_or(ActionsNamed::NONE, |at| named[at].ids)
    }

    /// The actions of `named`, a run of this book's, by id.
    pub fn actions(&self, named: ActionsNamed) -> &[ActionId] {
        &self.0.named_ids[named.range()]
    }

    pub fn get(&self, id: ActionId) -> Option<&Action> {
        self.0.actions.get(id.index())
    }

    /// Each action, in the order of its id.
    pub fn iter(&self) -> slice::Iter<'_, Action> {
        self.0.actions.iter()
    }

    /// Whether the book holds `id` with `rank` among its ranks, as a restored value that names an
    /// action at a rank needs.
    pub fn is_ranked(&self, id: ActionId, rank: Rank) -> bool {
        self.get(id).is_some_and(|action| action.has_rank(rank))
    }
}

impl<'a> IntoIterator for &'a ActionBook {
    type Item = &'a Action;
    type IntoIter = slice::Iter<'a, Action>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl Book for ActionBook {
    const SCRIPTS_ONLY: bool = false;
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use std::mem;
    use std::sync::Arc;

    use campfire_common::Ticks;
    use campfire_names::Filter;
    use campfire_units::ScriptBook;
    use campfire_values::{ActionId, NameId};

    use crate::action::Action;
    use crate::action_book::{ActionBook, ActionBookBuilder, PackageAction};
    use crate::action_cooldown::{ActionCooldown, PlayerCooling};
    use crate::rank_values::RankValues;

    impl ActionBook {
        /// The book's actions again as a load fills them, as a test adds an action after the
        /// book is built, which leaves it empty until its builder builds it again: a clone keeps
        /// the actions it shared.
        fn reopen(&mut self) -> ActionBookBuilder {
            let table = Arc::unwrap_or_clone(mem::take(&mut self.0));
            ActionBookBuilder {
                actions: table.actions.into_vec(),
                names: table.names,
            }
        }

        /// Loads `action` as the next action of a built book, as `ActionBookBuilder::load` does.
        pub fn load(&mut self, scripts: &ScriptBook, action: PackageAction<'_>) -> ActionId {
            let mut book = self.reopen();
            Arc::make_mut(&mut book.names).add((action.package, action.name));
            let id = book.load(scripts, action);
            *self = book.build();
            id
        }

        /// Adds `action`, named `name` in its package, or for its place after `name` when an
        /// action before it has that name, as a test adds several of one kind; its id.
        pub fn push(&mut self, name: &str, action: Action) -> ActionId {
            let mut book = self.reopen();
            let names = Arc::make_mut(&mut book.names);
            let id = names.try_add((action.package, name)).unwrap_or_else(|_| {
                let placed = format!("{name} {}", names.len());
                names.add((action.package, placed.as_str()))
            });
            book.actions.push(action);
            *self = book.build();
            id
        }

        /// Adds a rank to the action `id`: its last one's values, winding up `windup`.
        pub fn add_rank(&mut self, id: ActionId, windup: Ticks) {
            let mut book = self.reopen();
            let ranks = &mut book.actions[id.index()].ranks;
            let last = *ranks.last().expect("an action has a rank");
            ranks.push(RankValues { windup, ..last });
            *self = book.build();
        }

        /// Gives the action `id` the tag test `when`, as its data's `when` would.
        pub fn set_when(&mut self, id: ActionId, when: Option<Filter>) {
            let mut book = self.reopen();
            book.actions[id.index()].when = when;
            *self = book.build();
        }

        /// Gives the action `id` its player's cooldown, under the action `kept`, as its data's
        /// `cooldown_holder` and `cooldown_of` would.
        pub fn keep_on_player(&mut self, id: ActionId, kept: ActionId) {
            let mut book = self.reopen();
            book.actions[id.index()].cooldown = ActionCooldown::Player(PlayerCooling {
                kept,
                public: false,
            });
            *self = book.build();
        }
    }
}

#[cfg(test)]
mod tests {
    use campfire_common::Ticks;
    use campfire_math::Num;
    use campfire_script::HookSet;
    use campfire_units::PoolCost;

    use super::*;
    use crate::action::Aim;
    use crate::action_cooldown::{ActionCooldown, SlotCooling};
    use crate::action_kind::ActionKind;
    use crate::action_range::ActionRange;
    use crate::rank_values::{CostRun, RankValues};

    /// A cast of `package`, of one rank.
    fn action(package: PackageIndex) -> Action {
        Action {
            package,
            kind: ActionKind::Cast,
            passive: None,
            hold: None,
            when: None,
            aim: Aim::None,
            ranks: vec![RankValues {
                range: ActionRange::meters(Num::ZERO),
                min_range: None,
                clear_line: None,
                cooldown: Ticks::ZERO,
                cost: PoolCost::default(),
                windup: Ticks::ZERO,
                charges: None,
                toggle: None,
                channel: None,
                charge: None,
                resource_cost: CostRun::EMPTY,
            }],
            resource_costs: Box::default(),
            script: None,
            hooks: HookSet::default(),
            delivery: None,
            pays: None,
            cooldown: ActionCooldown::Unit(SlotCooling::default()),
        }
    }

    #[test]
    fn a_book_lists_the_actions_of_a_name_in_every_package_and_is_the_same_as_its_clone_alone() {
        // `strike` and `bolt` of package 0, then `strike` of package 1: ids 0, 1 and 2.
        let build = || {
            let [first, second] = [0, 1].map(PackageIndex::new);
            let mut book = ActionBook::default();
            let ids = [("strike", first), ("bolt", first), ("strike", second)]
                .map(|(name, package)| book.push(name, action(package)).index());
            assert_eq!(ids, [0, 1, 2]);
            book
        };
        let book = build();
        let named = |name| {
            let ids = book.actions(book.actions_named(name)).iter();
            ids.map(|id| id.index()).collect::<Vec<_>>()
        };
        assert_eq!(named("strike"), [0, 2]);
        assert_eq!(named("bolt"), [1]);
        assert_eq!(named("none"), [0; 0]);
        assert!(book.actions_named("none").is_empty());
        assert!(!book.actions_named("bolt").is_empty());
        let empty = ActionBook::default();
        assert_eq!(empty.actions(empty.actions_named("strike")), []);
        // Each action is its package's, by its id.
        let packages: Vec<_> = book.iter().map(|action| action.package).collect();
        assert_eq!(packages, [0, 0, 1].map(PackageIndex::new));
        // A clone shares the load's table; a book loaded again from the same actions is another.
        assert!(book.same(&book.clone()));
        assert!(!book.same(&build()));
        // A test's later load leaves a clone taken before it the actions it shared.
        let before = book.clone();
        let mut grown = book.clone();
        let third = grown.push("bolt", action(PackageIndex::new(1)));
        assert_eq!(third.index(), 3);
        assert_eq!(grown.actions(grown.actions_named("bolt")).len(), 2);
        assert_eq!(before.actions(before.actions_named("bolt")).len(), 1);
        assert!(before.same(&book) && !grown.same(&book));
    }
}
