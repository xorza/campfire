use std::any::TypeId;
use std::fmt;
use std::sync::Arc;

use campfire_values::{MatchScope, NameId, NameKey, NameKind, Named, Names, UnknownName};

use crate::typed_list::{TypedItem, TypedList};

/// The names of a match's ids, one table for each kind of id, found by the id's type: what the
/// load resolves the packages' names by, each module adding the tables of its own ids, and what
/// the match's `MatchNames` holds for its scripts.
#[derive(Debug, Default)]
pub struct KindNames(TypedList<dyn AnyTable>);

/// The names of the ids of type `I`.
#[derive(Debug)]
struct Table<I: NameId>(Arc<Names<I>>);

/// A table of the names of one kind of id, among the others.
trait AnyTable: TypedItem + fmt::Debug + Send + Sync {
    /// The type of its ids.
    fn id_type(&self) -> TypeId;

    /// Each name, by its id's place.
    fn texts(&self) -> Box<dyn Iterator<Item = &str> + '_>;

    /// A table of the same names, which a test's copy of the tables holds.
    #[cfg(feature = "internals")]
    fn clone_table(&self) -> Box<dyn AnyTable>;

    fn kind(&self) -> NameKind;

    /// Whether the table holds `name` in the scope of the match's own names; none for a kind
    /// whose names are each a package's own.
    fn has(&self, name: &str) -> Option<bool>;
}

/// What the tables say of a name of one kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameHeld {
    /// No table is of its kind.
    NoTable,
    /// Its kind's names are each a package's own, which no table of the match holds.
    PackageOwn,
    Held,
    Missing,
}

/// The names of the ids of one kind, by their places, as `KindNames::texts` gives them.
pub struct KindTexts<'a> {
    /// The type of the ids.
    pub id_type: TypeId,
    pub texts: Box<dyn Iterator<Item = &'a str> + 'a>,
}

/// Its kind, as the names stream.
impl fmt::Debug for KindTexts<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("KindTexts")
            .field("id_type", &self.id_type)
            .finish_non_exhaustive()
    }
}

impl<I: NameId + Named + 'static> AnyTable for Table<I>
where
    Names<I>: Send + Sync,
    I::Scope: MatchScope,
{
    fn id_type(&self) -> TypeId {
        TypeId::of::<I>()
    }

    fn texts(&self) -> Box<dyn Iterator<Item = &str> + '_> {
        Box::new(self.0.texts())
    }

    #[cfg(feature = "internals")]
    fn clone_table(&self) -> Box<dyn AnyTable> {
        Box::new(Self(Arc::clone(&self.0)))
    }

    fn kind(&self) -> NameKind {
        I::NAMES
    }

    fn has(&self, name: &str) -> Option<bool> {
        let scope = I::Scope::MATCH?;
        Some(self.0.named((scope, name)).is_some())
    }
}

impl KindNames {
    /// Puts in the names of the ids of type `I`, in place of those it held.
    pub fn set<I: NameId + Named + 'static>(&mut self, names: Arc<Names<I>>)
    where
        Names<I>: Send + Sync,
        I::Scope: MatchScope,
    {
        match self.0.get_mut::<Table<I>>() {
            Some(held) => *held = Table(names),
            None => {
                self.0.add(Box::new(Table(names)));
            }
        }
    }

    /// The names of the ids of type `I`; none when it holds no table of them.
    pub fn table<I: NameId + 'static>(&self) -> Option<&Arc<Names<I>>> {
        Some(&self.0.get::<Table<I>>()?.0)
    }

    /// The id of type `I` named `key`.
    pub fn named<I: NameId + 'static>(&self, key: impl NameKey<I::Scope>) -> Option<I> {
        self.table::<I>()?.named(key)
    }

    /// The id of type `I` named `key`; an error for a name the match does not have, of `I`'s
    /// kind, or of a kind the match declares no table of.
    pub fn try_named<I: NameId + Named + 'static>(
        &self,
        key: impl NameKey<I::Scope>,
    ) -> Result<I, UnknownName> {
        self.named::<I>(key)
            .ok_or_else(|| UnknownName::new(I::NAMES, key.text()))
    }

    /// Whether a table of kind `kind` holds `name` in the scope of the match's own names.
    pub fn has(&self, kind: NameKind, name: &str) -> NameHeld {
        let Some(table) = self.0.iter().find(|table| table.kind() == kind) else {
            return NameHeld::NoTable;
        };
        match table.has(name) {
            None => NameHeld::PackageOwn,
            Some(true) => NameHeld::Held,
            Some(false) => NameHeld::Missing,
        }
    }

    /// Each table's names, by the type of its ids, in the order they were put in, as the script
    /// view makes its strings of them.
    pub fn texts(&self) -> impl Iterator<Item = KindTexts<'_>> {
        self.0.iter().map(|table| KindTexts {
            id_type: table.id_type(),
            texts: table.texts(),
        })
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use crate::kind_names::KindNames;
    use crate::typed_list::TypedList;

    /// The same tables, each shared, as a test's change of the match's names copies them.
    impl Clone for KindNames {
        fn clone(&self) -> Self {
            let mut tables = TypedList::default();
            for table in &self.0 {
                tables.add(table.clone_table());
            }
            Self(tables)
        }
    }
}
