use std::any::Any;
use std::error::Error;
use std::fmt;

use campfire_common::DeclaredName;
use campfire_sim::Capability;
use campfire_values::{PackageIndex, PackageName, PackagePath, UnknownName};
use thiserror::Error;

/// Why a patch does not make its value whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum PatchError {
    /// It lacks `field`, which the value needs.
    #[error("missing field `{0}`")]
    Missing(&'static str),
    /// The value's rule, as its text says, refuses what it holds.
    #[error("{0}")]
    Refused(&'static str),
}

/// What the package load did not check and a match's books cannot hold: each in the package at
/// its place among the match's packages, the mode's 0.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum BookError {
    /// Data at `at` names what the mode or its packages do not have.
    #[error("{at}")]
    Unknown {
        at: BookAt,
        #[source]
        name: UnknownName,
    },
    /// Data names a script at `path` that the package does not hold.
    #[error("no script {path}")]
    Script {
        package: PackageIndex,
        path: PackagePath,
    },
    /// Data names a script of the package `name`, which is no rules package of the mode.
    #[error("a script of {name}, no rules package of the mode")]
    ScriptPackage {
        package: PackageIndex,
        name: PackageName,
    },
    /// Data at `at` uses `capability`, which the mode does not declare.
    #[error("{at} uses {capability:?}, which the mode does not declare")]
    Undeclared { at: BookAt, capability: Capability },
    /// Data at `at` breaks a rule of the module that reads it.
    #[error("{at}")]
    Rule {
        at: BookAt,
        #[source]
        problem: Problem,
    },
}

/// Why a list of names the mode declares, as its pools or its players' resources, does not load.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum NamesListError {
    /// More names than the ids of their kind count.
    #[error("more names than their ids count")]
    TooMany,
    /// A name the list holds already.
    #[error("{0} twice")]
    Repeated(DeclaredName),
}

/// Why a mode's `[defaults]` does not read: a fault of its data.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum DefaultsError {
    /// A value that is no table of sections.
    #[error("defaults is no table of sections")]
    NotSections,
    /// A key no section of a unit type takes.
    #[error("defaults.{0} is no section of a unit type")]
    NoSection(String),
    /// A value that is no table, or a section that reads no fields by name.
    #[error("defaults.{0} is no table of its section's fields")]
    NotFields(String),
    /// A field its section does not read.
    #[error("defaults.{section}.{field} is no field of its section")]
    NoField { section: String, field: String },
}

/// Where in a package a book finds what it refuses, as a book error names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BookPlace {
    UnitType(TypePlace),
    /// The entry `name` of a package's table `table`, as `actions`, or of the mode's, as `pools`.
    Entry {
        table: &'static str,
        name: DeclaredName,
    },
    /// The mode's section of the key.
    Section(&'static str),
    /// The map's section of the key.
    MapSection(&'static str),
    /// The mode's map, its units and markers.
    Map,
    /// The mode's teams and their relations.
    Teams,
    /// The match's unit types and tags.
    Types,
}

/// Each place by the path a data file names it by.
impl fmt::Display for BookPlace {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnitType(unit_type) => write!(f, "{unit_type}"),
            Self::Entry { table, name } => write!(f, "{table}.{name}"),
            Self::Section(key) => write!(f, "the mode's [{key}]"),
            Self::MapSection(key) => write!(f, "the map's [{key}]"),
            Self::Map => f.write_str("the map"),
            Self::Teams => f.write_str("the mode's teams"),
            Self::Types => f.write_str("the match's unit types"),
        }
    }
}

/// A unit type, as a book error names it: the avatar its package stands as, or a type by the name
/// its package declares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypePlace {
    Avatar,
    Declared(DeclaredName),
}

impl fmt::Display for TypePlace {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Avatar => f.write_str("the avatar"),
            Self::Declared(name) => write!(f, "unit type {name}"),
        }
    }
}

/// A module's own error of a rule its data breaks, whatever its type, as the module that reads the
/// data knows its rules and the layers below it do not; a caller above reads it by its type.
pub struct Problem(Box<dyn ProblemValue>);

/// A module's error as a problem holds it.
trait ProblemValue: Any + Error + Send + Sync {
    fn clone_box(&self) -> Box<dyn ProblemValue>;

    fn eq_dyn(&self, other: &dyn ProblemValue) -> bool;
}

impl<E: Error + Clone + PartialEq + Send + Sync + 'static> ProblemValue for E {
    fn clone_box(&self) -> Box<dyn ProblemValue> {
        Box::new(self.clone())
    }

    fn eq_dyn(&self, other: &dyn ProblemValue) -> bool {
        let other: &dyn Any = other;
        other.downcast_ref::<E>() == Some(self)
    }
}

impl Problem {
    /// `problem`, a module's error.
    pub(crate) fn new<E: Error + Clone + PartialEq + Send + Sync + 'static>(problem: E) -> Self {
        Self(Box::new(problem))
    }

    /// The module's error, if it is an `E`.
    pub fn get<E: 'static>(&self) -> Option<&E> {
        let problem: &dyn Any = &*self.0;
        problem.downcast_ref()
    }
}

impl Clone for Problem {
    fn clone(&self) -> Self {
        Self(self.0.clone_box())
    }
}

impl PartialEq for Problem {
    fn eq(&self, other: &Self) -> bool {
        self.0.eq_dyn(&*other.0)
    }
}

impl Eq for Problem {}

impl fmt::Debug for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&*self.0, f)
    }
}

/// The module's error's own message.
impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&*self.0, f)
    }
}

/// The module's error's own source.
impl Error for Problem {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.0.source()
    }
}

/// Where a book finds what it refuses: a place of the package at `package` among the match's
/// packages, the mode's 0.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookAt {
    pub package: PackageIndex,
    pub place: BookPlace,
}

impl BookAt {
    /// The place `place` of the mode's own package.
    pub const fn mode(place: BookPlace) -> Self {
        Self {
            package: PackageIndex::MODE,
            place,
        }
    }

    /// The error of `problem`, a rule of a module that data here breaks.
    pub fn rule<E: Error + Clone + PartialEq + Send + Sync + 'static>(
        self,
        problem: E,
    ) -> BookError {
        BookError::Rule {
            at: self,
            problem: Problem::new(problem),
        }
    }

    /// The error of `name`, which data here names and the match does not have.
    pub const fn unknown(self, name: UnknownName) -> BookError {
        BookError::Unknown { at: self, name }
    }
}

/// Its place, as a data file names it.
impl fmt::Display for BookAt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.place, f)
    }
}
