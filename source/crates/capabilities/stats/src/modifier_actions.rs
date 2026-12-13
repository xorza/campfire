use campfire_actions::{ActionBook, ActionData, ActionKind, ActionsData};
use campfire_common::DeclaredName;
use campfire_declarations::{BookCx, BookError, BookPlace, ById, ByIdBuilder, PerId, Section};
use campfire_names::UnknownName;
use campfire_values::{ActionId, ModifierId, Named, PackageIndex};

use crate::error::ModifierActionError;
use crate::modifier_book::ModifierBook;
use crate::modifier_data::ModifierData;
use crate::modifiers_data::ModifiersData;

/// The actions a modifier runs at its carrier, package data and not state: each interval's, of
/// the `interval` kind, and its start's and its expiry's, of the `start` kind
/// (04-capabilities/stats.md, A modifier's interval may cast an action;
/// 04-capabilities/stats.md, A modifier's start may cast an action; 04-capabilities/stats.md, A
/// modifier may act as it expires).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModifierActions {
    pub interval: Option<ActionId>,
    pub start: Option<ActionId>,
    pub expire: Option<ActionId>,
}

impl PerId<ModifierId> for ModifierActions {
    const SCRIPTS_ONLY: bool = true;
}

impl ModifierActions {
    /// The actions of each modifier that names any, actions of its package; an error for a name
    /// the package does not have.
    pub(crate) fn book(cx: &BookCx<'_>) -> Result<ById<ModifierId, Self>, BookError> {
        let actions = cx.book::<ActionBook>()?;
        let modifiers = cx.book::<ModifierBook>()?;
        let mut book = ByIdBuilder::default();
        for (package, source) in cx.packages() {
            let data = source.content.get::<ModifiersData>().into_iter();
            for (name, modifier) in data.flat_map(|data| &data.0) {
                let listed = [
                    &modifier.interval_action,
                    &modifier.start_action,
                    &modifier.expire_action,
                ];
                if listed.iter().all(|action| action.is_none()) {
                    continue;
                }
                let id = modifiers
                    .names()
                    .named((package, name.as_str()))
                    .expect("the modifier book holds each package's modifiers");
                let named = |action: &Option<DeclaredName>| {
                    let Some(action) = action else {
                        return Ok(None);
                    };
                    let id = actions.names().named((package, action.as_str()));
                    id.map(Some).ok_or_else(|| {
                        let unknown = UnknownName::new(ActionId::NAMES, action);
                        BookError::unknown(package, Self::at(name), unknown)
                    })
                };
                let names = Self {
                    interval: named(&modifier.interval_action)?,
                    start: named(&modifier.start_action)?,
                    expire: named(&modifier.expire_action)?,
                };
                book.set(id, names);
            }
        }
        Ok(book.build())
    }

    /// The rule of the modifiers' actions: a modifier's `interval_action` names an action of its
    /// package of the `interval` kind, and the modifier has an interval, and its `start_action`
    /// and its `expire_action` one of the `start` kind, which the actions' rule keeps out of slots
    /// and loadouts. A name the package does not have is the books' problem.
    pub(crate) fn rule(cx: &BookCx<'_>) -> Result<(), BookError> {
        let kind = |package, id: &DeclaredName| {
            let actions = cx.package(package).content.get::<ActionsData>();
            let action = actions.and_then(|actions| actions.0.get(id));
            action.map(ActionData::kind)
        };
        for (package, source) in cx.packages() {
            let data = source.content.get::<ModifiersData>().into_iter();
            for (name, modifier) in data.flat_map(|data| &data.0) {
                Self::modifier_rule(package, name, modifier, |id| kind(package, id))?;
            }
        }
        Ok(())
    }

    /// The rule of the actions of `modifier`, `name` of `package`, of the actions whose kinds
    /// `kind` gives.
    fn modifier_rule(
        package: PackageIndex,
        name: &DeclaredName,
        modifier: &ModifierData,
        kind: impl Fn(&DeclaredName) -> Option<ActionKind>,
    ) -> Result<(), BookError> {
        let broken = |problem| BookError::rule(package, Self::at(name), problem);
        if let Some(action) = &modifier.interval_action {
            if kind(action).is_some_and(|kind| kind != ActionKind::Interval) {
                return Err(broken(ModifierActionError::NotInterval(action.clone())));
            }
            if modifier.interval_ms.is_none() {
                return Err(broken(ModifierActionError::NoInterval));
            }
        }
        let starts = [&modifier.start_action, &modifier.expire_action];
        for action in starts.into_iter().flatten() {
            if kind(action).is_some_and(|kind| kind != ActionKind::Start) {
                return Err(broken(ModifierActionError::NotStart(action.clone())));
            }
        }
        Ok(())
    }

    /// The place of the modifier `name`.
    fn at(name: &DeclaredName) -> BookPlace {
        BookPlace::Entry {
            table: ModifiersData::KEY,
            name: name.clone(),
        }
    }
}
