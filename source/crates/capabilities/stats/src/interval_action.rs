use campfire_actions::{ActionBook, ActionData, ActionKind, ActionsData, Targeting, TypeSlotsData};
use campfire_declarations::{
    BookCx, BookError, BookPlace, ById, ByIdBuilder, PerId, Section, SourceKind,
};
use campfire_names::UnknownName;
use campfire_values::{ActionId, ModifierId, Named};

use crate::error::IntervalActionError;
use crate::modifier_book::ModifierBook;
use crate::modifiers_data::ModifiersData;

/// The action of the `interval` kind a modifier's source runs at its carrier each interval,
/// package data and not state (streams-fire-and-poison.md, A modifier's interval may cast an
/// action).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IntervalAction(pub ActionId);

impl PerId<ModifierId> for IntervalAction {
    const SCRIPTS_ONLY: bool = true;
}

impl IntervalAction {
    /// The interval action of each modifier that names one, an action of its package; an error
    /// for a name the package does not have.
    pub(crate) fn book(cx: &BookCx<'_>) -> Result<ById<ModifierId, Self>, BookError> {
        let actions = cx.book::<ActionBook>()?;
        let modifiers = cx.book::<ModifierBook>()?;
        let mut book = ByIdBuilder::default();
        for (package, source) in cx.packages() {
            let data = source.content.get::<ModifiersData>().into_iter();
            for (name, modifier) in data.flat_map(|data| &data.0) {
                let Some(action) = &modifier.interval_action else {
                    continue;
                };
                let id = modifiers
                    .names()
                    .named((package, name.as_str()))
                    .expect("the modifier book holds each package's modifiers");
                let Some(action) = actions.names().named((package, action.as_str())) else {
                    let at = BookPlace::Entry {
                        table: ModifiersData::KEY,
                        name: name.clone(),
                    };
                    let unknown = UnknownName::new(ActionId::NAMES, action);
                    return Err(BookError::unknown(package, at, unknown));
                };
                book.set(id, Self(action));
            }
        }
        Ok(book.build())
    }

    /// The rule of the interval actions: a modifier's `interval_action` names an action of its
    /// package of the `interval` kind, and the modifier has an interval; no unit type's slots and
    /// no loadout name one, as it runs only as an interval comes; and each aims at a unit. A name
    /// the package does not have is the books' problem.
    pub(crate) fn rule(cx: &BookCx<'_>) -> Result<(), BookError> {
        let kind = |package, id| {
            let actions = cx.package(package).content.get::<ActionsData>();
            let action = actions.and_then(|actions| actions.0.get(id));
            action.map(ActionData::kind)
        };
        for (package, source) in cx.packages() {
            let data = source.content.get::<ModifiersData>().into_iter();
            for (name, modifier) in data.flat_map(|data| &data.0) {
                let Some(action) = &modifier.interval_action else {
                    continue;
                };
                let at = BookPlace::Entry {
                    table: ModifiersData::KEY,
                    name: name.clone(),
                };
                if kind(package, action).is_some_and(|kind| kind != ActionKind::Interval) {
                    let problem = IntervalActionError::NotInterval(action.clone());
                    return Err(BookError::rule(package, at, problem));
                }
                if modifier.interval_ms.is_none() {
                    return Err(BookError::rule(
                        package,
                        at,
                        IntervalActionError::NoInterval,
                    ));
                }
            }
        }
        for unit in cx.types() {
            let slots = unit.data.section::<TypeSlotsData>().into_iter();
            for id in slots.flat_map(|slots| slots.0.values()).flatten() {
                if kind(unit.package, id) == Some(ActionKind::Interval) {
                    let at = BookPlace::UnitType(unit.place());
                    let problem = IntervalActionError::Named(id.clone());
                    return Err(BookError::rule(unit.package, at, problem));
                }
            }
        }
        for (package, source) in cx.packages() {
            let actions = source.content.get::<ActionsData>().into_iter();
            let intervals = actions
                .flat_map(|actions| &actions.0)
                .filter(|(_, action)| action.kind() == ActionKind::Interval);
            for (id, action) in intervals {
                let at = BookPlace::Entry {
                    table: ActionsData::KEY,
                    name: id.clone(),
                };
                if matches!(source.kind, SourceKind::Loadout) {
                    let problem = IntervalActionError::Named(id.clone());
                    return Err(BookError::rule(package, at, problem));
                }
                if !matches!(action.keys.targeting, Targeting::Unit(_)) {
                    return Err(BookError::rule(package, at, IntervalActionError::Aims));
                }
            }
        }
        Ok(())
    }
}
