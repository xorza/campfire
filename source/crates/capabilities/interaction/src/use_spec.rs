use campfire_actions::ActionBook;
use campfire_declarations::{BookCx, BookError, BookPlace, ById, ByIdBuilder, PerId};
use campfire_names::{Filter, UnknownName};
use campfire_units::UnitTypes;
use campfire_values::{ActionId, Named, Relation, TagSet, UnitType};

use crate::use_data::{TypeUsesData, UseData};

/// An object type's use as a match reads it, package data and not state: the action of the `use`
/// kind a user's use slot runs at it, the units that may use it, and the tags its unit holds while
/// it may be used, any when none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UseSpec {
    action: ActionId,
    users: Filter,
    open: Option<Filter>,
}

impl UseSpec {
    pub const fn new(action: ActionId, users: Filter, open: Option<Filter>) -> Self {
        Self {
            action,
            users,
            open,
        }
    }

    /// Whether an object of it of `tags` may be used: one of no `open`, or of tags it selects
    /// (04-capabilities/interaction.md, A use may need its object's tags).
    pub fn opens(self, tags: TagSet) -> bool {
        self.open.is_none_or(|open| open.selects_tags(tags))
    }

    pub const fn action(self) -> ActionId {
        self.action
    }

    /// Whether its users select a unit of `tags` whose team the object's team regards with
    /// `relation`.
    pub const fn admits(self, relation: Relation, tags: TagSet) -> bool {
        self.users.selects(relation, tags)
    }
}

/// An object type's uses as a match reads them, in their order, of which a user takes the first
/// that its object's tags open and whose users admit the user (04-capabilities/interaction.md, A
/// type may hold several uses).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UseSpecs(Box<[UseSpec]>);

impl FromIterator<UseSpec> for UseSpecs {
    fn from_iter<I: IntoIterator<Item = UseSpec>>(specs: I) -> Self {
        Self(specs.into_iter().collect())
    }
}

impl<const N: usize> From<[UseSpec; N]> for UseSpecs {
    fn from(specs: [UseSpec; N]) -> Self {
        Self::from_iter(specs)
    }
}

impl<'a> IntoIterator for &'a UseSpecs {
    type Item = &'a UseSpec;
    type IntoIter = std::slice::Iter<'a, UseSpec>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

impl UseSpecs {
    pub fn iter(&self) -> std::slice::Iter<'_, UseSpec> {
        self.0.iter()
    }

    /// The first of its uses an object of `tags` opens and whose users admit a unit of
    /// `user_tags` whose team the object's team regards with `relation`.
    pub fn first(&self, tags: TagSet, relation: Relation, user_tags: TagSet) -> Option<UseSpec> {
        self.0
            .iter()
            .find(|spec| spec.opens(tags) && spec.admits(relation, user_tags))
            .copied()
    }
}

impl PerId<UnitType> for UseSpecs {
    const SCRIPTS_ONLY: bool = false;
}

impl UseSpecs {
    /// The uses of each object type that stands, each action among its package's and its users
    /// among the match's tags; an error for a name the package or the match does not have.
    pub fn book(cx: &BookCx<'_>) -> Result<ById<UnitType, Self>, BookError> {
        let actions = cx.book::<ActionBook>()?;
        let tags = cx.fact::<UnitTypes>()?.tags();
        let mut book = ByIdBuilder::default();
        for unit in cx.standing() {
            let Some(data) = unit.data.section::<TypeUsesData>() else {
                continue;
            };
            let spec = |data: &UseData| {
                let action = actions.names().named((unit.package, data.action.as_str()));
                let action =
                    action.ok_or_else(|| UnknownName::new(ActionId::NAMES, &data.action))?;
                let users = Filter::resolve(&data.users, tags)?;
                let open = data.open.as_ref();
                let open = open.map(|open| Filter::resolve(open.filter(), tags));
                Ok(UseSpec::new(action, users, open.transpose()?))
            };
            let at = || BookPlace::UnitType(unit.place());
            let specs: Result<Self, UnknownName> = data.0.iter().map(spec).collect();
            let specs = specs.map_err(|name| BookError::unknown(unit.package, at(), name))?;
            book.set(unit.unit_type, specs);
        }
        Ok(book.build())
    }
}
