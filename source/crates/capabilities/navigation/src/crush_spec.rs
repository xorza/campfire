use campfire_actions::{ActionBook, ActionData, ActionKind, ActionsData, Targeting, TypeSlotsData};
use campfire_declarations::{
    BookCx, BookError, BookPlace, ById, ByIdBuilder, PerId, Section, SourceKind,
};
use campfire_names::{Filter, UnknownName};
use campfire_units::UnitTypes;
use campfire_values::{ActionId, Named, Relations, TagSet, Team, UnitType};

use crate::crush_data::CrushData;
use crate::error::CrushError;

/// A crusher's type as a match reads it, package data and not state: the units it drives
/// through and over, and the action of the `crush` kind it runs at each it drives over
/// (04-capabilities/navigation.md, A type may crush).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CrushSpec {
    pub crushes: Filter,
    pub action: ActionId,
}

/// A unit as a crush reads it: its team, if any, the crush of its type, if any, its tags, and
/// whether it walks this tick, as a crusher that stands crushes nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CrushSide {
    pub(crate) team: Option<Team>,
    pub(crate) crush: Option<Filter>,
    pub(crate) tags: TagSet,
    pub(crate) walks: bool,
}

impl PerId<UnitType> for CrushSpec {
    const SCRIPTS_ONLY: bool = false;
}

impl CrushSpec {
    /// The crush of each type that stands, its action among its package's and its filter among
    /// the match's tags; an error for a name the package or the match does not have.
    pub(crate) fn book(cx: &BookCx<'_>) -> Result<ById<UnitType, Self>, BookError> {
        let actions = cx.book::<ActionBook>()?;
        let tags = cx.fact::<UnitTypes>()?.tags();
        let mut book = ByIdBuilder::default();
        for unit in cx.standing() {
            let Some(data) = unit.data.section::<CrushData>() else {
                continue;
            };
            let spec = || {
                let action = actions.names().named((unit.package, data.action.as_str()));
                let action =
                    action.ok_or_else(|| UnknownName::new(ActionId::NAMES, &data.action))?;
                Ok(Self {
                    crushes: Filter::resolve(&data.crushes, tags)?,
                    action,
                })
            };
            let at = || BookPlace::UnitType(unit.place());
            let spec = spec().map_err(|name| BookError::unknown(unit.package, at(), name))?;
            book.set(unit.unit_type, spec);
        }
        Ok(book.build())
    }

    /// The rule of the crushes: each `crush` section names an action of its package of the
    /// `crush` kind; no unit type's slots and no loadout name one, as it runs only as its crusher
    /// drives over a unit; and each aims at a unit. A name the package does not have is the
    /// books' problem (04-capabilities/navigation.md, A crush is the crusher's action).
    pub(crate) fn rule(cx: &BookCx<'_>) -> Result<(), BookError> {
        let kind = |package, id| {
            let actions = cx.package(package).content.get::<ActionsData>();
            let action = actions.and_then(|actions| actions.0.get(id));
            action.map(ActionData::kind)
        };
        for unit in cx.types() {
            let at = || BookPlace::UnitType(unit.place());
            if let Some(crush) = unit.data.section::<CrushData>() {
                let kind = kind(unit.package, &crush.action);
                if kind.is_some_and(|kind| kind != ActionKind::Crush) {
                    let problem = CrushError::NotCrush(crush.action.clone());
                    return Err(BookError::rule(unit.package, at(), problem));
                }
            }
            let slots = unit.data.section::<TypeSlotsData>().into_iter();
            for id in slots.flat_map(|slots| slots.0.values()).flatten() {
                if kind(unit.package, id) == Some(ActionKind::Crush) {
                    let problem = CrushError::Named(id.clone());
                    return Err(BookError::rule(unit.package, at(), problem));
                }
            }
        }
        for (package, source) in cx.packages() {
            let actions = source.content.get::<ActionsData>().into_iter();
            let crushes = actions
                .flat_map(|actions| &actions.0)
                .filter(|(_, action)| action.kind() == ActionKind::Crush);
            for (id, action) in crushes {
                let at = BookPlace::Entry {
                    table: ActionsData::KEY,
                    name: id.clone(),
                };
                if matches!(source.kind, SourceKind::Loadout) {
                    return Err(BookError::rule(package, at, CrushError::Named(id.clone())));
                }
                if !matches!(action.keys.targeting, Targeting::Unit(_)) {
                    return Err(BookError::rule(package, at, CrushError::Aims));
                }
            }
        }
        Ok(())
    }
}

impl CrushSide {
    /// A unit of `team` and `tags` that crushes nothing, whether it walks or not.
    pub(crate) const fn crushed(team: Option<Team>, tags: TagSet) -> Self {
        Self {
            team,
            crush: None,
            tags,
            walks: false,
        }
    }

    /// Whether it crushes `other`, as `relations` say how their teams regard each other: it
    /// walks, its crush selects the other, and both have a team.
    pub(crate) fn crushes(self, other: Self, relations: &Relations) -> bool {
        let (Some(crush), Some(team), Some(theirs)) = (self.crush, self.team, other.team) else {
            return false;
        };
        self.walks && crush.selects(relations.between(team, theirs), other.tags)
    }

    /// Whether it and `other` pass through each other as one crushes the other.
    pub(crate) fn passes(self, other: Self, relations: &Relations) -> bool {
        self.crushes(other, relations) || other.crushes(self, relations)
    }
}
