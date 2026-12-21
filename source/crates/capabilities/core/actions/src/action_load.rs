use std::sync::Arc;

use campfire_common::DeclaredName;
use campfire_declarations::{BookAt, BookCx, BookError, BookPlace, Fact, Section};
use campfire_names::{KindNames, TagNames};
use campfire_units::{ScriptBook, StatId, UnitTypes};
use campfire_values::{ActionId, Named, Names, PackageIndex, Param, UnknownName};

use crate::action_book::{ActionBook, ActionBookBuilder, PackageAction};
use crate::action_data::ActionData;
use crate::action_names::ActionNames;
use crate::action_parts::ActionParts;
use crate::action_ranks::ActionRanks;
use crate::actions_data::ActionsData;
use crate::delivery::DeliveryAims;
use crate::effect_list_book::{EffectListBook, EffectListBuilder};
use crate::effect_names::EffectNames;
use crate::error::ActionError;

/// Every package's actions as a match loads them: the book, and each action's effect lists.
#[derive(Debug, Default)]
pub(crate) struct ActionLoad {
    pub(crate) book: ActionBook,
    pub(crate) effects: EffectListBook,
}

impl Fact for ActionLoad {}

/// An `ActionLoad` as the load fills it.
#[derive(Debug)]
struct ActionLoading {
    book: ActionBookBuilder,
    effects: EffectListBuilder,
}

impl ActionLoad {
    /// Every package's actions, package by package, each by its id, of the ranks its slots give
    /// it, but a rules package's, which no match loads; an error for a name the match does not
    /// have, or an action that breaks a rule.
    pub(crate) fn build(cx: &BookCx<'_>) -> Result<Self, BookError> {
        let names = LoadNames::of(cx)?;
        let action_names = Arc::clone(cx.names::<ActionId>()?);
        let mut load = ActionLoading {
            book: ActionBookBuilder::named(action_names),
            effects: EffectListBuilder::default(),
        };
        for action in Self::loaded(cx, cx.fact::<ActionRanks>()?) {
            load.action(cx, &names, action)?;
        }
        Ok(Self {
            book: load.book.build(),
            effects: load.effects.build(),
        })
    }

    /// Each action's name in its package, as `build` loads them: given before any loads, so an
    /// effect list resolves an action of its package that loads after its own.
    pub(crate) fn names(cx: &BookCx<'_>) -> Result<Arc<Names<ActionId>>, BookError> {
        let mut names = Names::default();
        for Loaded { index, id, .. } in Self::loaded(cx, cx.fact::<ActionRanks>()?) {
            names.add((index, id.as_str()));
        }
        Ok(Arc::new(names))
    }

    /// Every package's actions, package by package, each by its id, of the ranks `ranks` gives
    /// it, but a rules package's.
    fn loaded<'c>(cx: &BookCx<'c>, ranks: &'c ActionRanks) -> impl Iterator<Item = Loaded<'c>> {
        cx.packages().flat_map(move |(index, package)| {
            let actions = package.content.get::<ActionsData>().into_iter();
            actions
                .flat_map(|actions| &actions.0)
                .filter_map(move |(id, data)| {
                    let ranks = ranks.of(index, id.as_str())?;
                    Some(Loaded {
                        index,
                        id,
                        data,
                        ranks,
                    })
                })
        })
    }
}

impl ActionLoading {
    /// Loads `loaded`, with its script, its params and its effect lists.
    fn action(
        &mut self,
        cx: &BookCx<'_>,
        names: &LoadNames<'_>,
        loaded: Loaded<'_>,
    ) -> Result<ActionId, BookError> {
        let Loaded {
            index,
            id,
            data,
            ranks,
        } = loaded;
        let at = || BookAt {
            package: index,
            place: BookPlace::Entry {
                table: ActionsData::KEY,
                name: id.clone(),
            },
        };
        let script = data.keys.script.as_ref().map(|path| cx.script(index, path));
        let script = script.transpose()?;
        let parts = ActionParts::of(data, index, ranks, cx.rate(), &names.action());
        let parts = parts.map_err(|error| ActionLoad::error(index, id, error))?;
        let action = self.book.load(
            names.scripts,
            PackageAction {
                package: index,
                name: id.as_str(),
                data,
                script,
                parts,
            },
        );
        // Each stat a param scales by is the mode's: stats builds the params' table from them.
        let scaled = data.keys.params.values().filter_map(|param| match param {
            Param::Scaling(scaling) => Some(scaling.ratios.keys().chain(scaling.bonus.keys())),
            Param::Ranked(_) => None,
        });
        let stats = names.tables.table::<StatId>();
        let unknown = scaled
            .flatten()
            .find(|stat| stats.is_none_or(|stats| stats.named(stat.name()).is_none()));
        if let Some(stat) = unknown {
            return Err(at().unknown(UnknownName::new(StatId::NAMES, stat)));
        }
        // A kind whose own effect ends its `on_resolve` holds a list though its data writes none.
        let lists =
            !(data.on_resolve.is_empty() && data.on_hit.is_empty() && data.on_end.is_empty());
        if lists || data.section.resolves().is_some() {
            let pushed = self.effects.push(action, data, names.effects(data, index));
            pushed.map_err(|error| ActionLoad::error(index, id, error))?;
        }
        Ok(action)
    }
}

impl ActionLoad {
    /// The book error of `error`, which the data of `action` of the package at `package` gives.
    fn error(package: PackageIndex, action: &DeclaredName, error: ActionError) -> BookError {
        let place = BookPlace::Entry {
            table: ActionsData::KEY,
            name: action.clone(),
        };
        let at = BookAt { package, place };
        match error {
            ActionError::Problem(problem) => at.rule(problem),
            ActionError::Unknown(name) => at.unknown(name),
        }
    }

    /// Every package's actions, as their load holds them.
    pub(crate) fn book(cx: &BookCx<'_>) -> Result<ActionBook, BookError> {
        Ok(cx.fact::<Self>()?.book.clone())
    }

    /// Every action's effect lists, as their load holds them.
    pub(crate) fn effects(cx: &BookCx<'_>) -> Result<EffectListBook, BookError> {
        Ok(cx.fact::<Self>()?.effects.clone())
    }
}

/// An action to load: its package's place, its id, its data, and its ranks.
#[derive(Debug, Clone, Copy)]
struct Loaded<'d> {
    index: PackageIndex,
    id: &'d DeclaredName,
    data: &'d ActionData,
    ranks: u8,
}

/// The tables an action's names resolve by: the match's names of every kind, its unit types'
/// tags, and how its delivery types aim.
#[derive(Debug)]
struct LoadNames<'c> {
    scripts: &'c ScriptBook,
    tables: KindNames,
    tags: &'c TagNames,
    aims: Option<&'c DeliveryAims>,
}

impl<'c> LoadNames<'c> {
    fn of(cx: &'c BookCx<'c>) -> Result<Self, BookError> {
        Ok(Self {
            scripts: cx.book::<ScriptBook>()?,
            tables: cx.kind_names()?,
            tags: cx.fact::<UnitTypes>()?.tags(),
            aims: cx.fact_if::<DeliveryAims>()?,
        })
    }

    /// The names of an action's data.
    const fn action(&self) -> ActionNames<'_> {
        ActionNames::new(&self.tables, self.tags, self.aims)
    }

    /// The names of the lists of `action`, of the package at `package`.
    const fn effects<'n>(
        &'n self,
        action: &'n ActionData,
        package: PackageIndex,
    ) -> EffectNames<'n> {
        EffectNames::new(&self.tables, self.tags, &action.keys.params, package)
    }
}
