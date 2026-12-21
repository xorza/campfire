use std::collections::{BTreeMap, BTreeSet};

use campfire_common::DeclaredName;
use campfire_names::KindNames;
use campfire_values::NameKind;

use crate::fact::Fact;

/// How the load checks a name of each kind that no table of ids holds, as the module that owns
/// the kind declares it: a fact the modules add to, each its own kinds, so a kind of a module the
/// match does not run has no check, and no name (02-engine-core.md, A module checks the rules of
/// its own data).
#[derive(Debug, Default)]
pub struct NameChecks(BTreeMap<NameKind, NameCheck>);

/// How the load checks a name of one kind.
#[derive(Debug)]
enum NameCheck {
    /// One of the names the packages' data declares.
    Declared(BTreeSet<DeclaredName>),
    /// A name `held` finds in the match's tables, as a cost's names a pool or a resource.
    Resolved(fn(&KindNames, &str) -> bool),
    /// Read by its text, as a filter's, which the load checks apart: no name of a table.
    Text,
}

impl Fact for NameChecks {}

impl NameChecks {
    /// Adds `names`, declared of `kind`, whose names are then those its data declares alone.
    pub fn extend<'n>(
        &mut self,
        kind: NameKind,
        names: impl IntoIterator<Item = &'n DeclaredName>,
    ) {
        let check = self
            .0
            .entry(kind)
            .or_insert_with(|| NameCheck::Declared(BTreeSet::new()));
        let NameCheck::Declared(declared) = check else {
            panic!("the names of {kind} are declared, or checked otherwise, not both");
        };
        declared.extend(names.into_iter().cloned());
    }

    /// Checks a name of `kind` by `held`, of the match's tables.
    pub fn resolved(&mut self, kind: NameKind, held: fn(&KindNames, &str) -> bool) {
        self.only(kind, NameCheck::Resolved(held));
    }

    /// Leaves a name of `kind` to the check of its text.
    pub fn by_text(&mut self, kind: NameKind) {
        self.only(kind, NameCheck::Text);
    }

    fn only(&mut self, kind: NameKind, check: NameCheck) {
        let held = self.0.insert(kind, check);
        assert!(held.is_none(), "{kind} is checked one way");
    }

    /// Whether the match has `name` of `kind`, the tables `tables`; none for a kind read by its
    /// text, and false for a kind no module checks, of no module the match runs.
    pub fn has(&self, tables: &KindNames, kind: NameKind, name: &str) -> Option<bool> {
        match self.0.get(&kind) {
            Some(NameCheck::Declared(names)) => Some(names.contains(name)),
            Some(NameCheck::Resolved(held)) => Some(held(tables, name)),
            Some(NameCheck::Text) => None,
            None => Some(false),
        }
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use campfire_values::NameKind;

    use crate::name_checks::NameChecks;

    impl NameChecks {
        /// Whether a module checks names of `kind`, as a test of the release asks of each kind its
        /// scripts may name.
        pub fn checks(&self, kind: NameKind) -> bool {
            self.0.contains_key(&kind)
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use campfire_values::{ActionId, ItemId, Named, Names, PerkId, Tag, Team};

    use super::*;

    #[test]
    fn each_kind_answers_by_its_own_check() {
        let mut checks = NameChecks::default();
        let sword = DeclaredName::new("sword").unwrap();
        checks.extend(ItemId::NAMES, [&sword]);
        checks.extend(ActionId::NAMES, []);
        checks.resolved(PerkId::NAMES, |tables, name| {
            tables.named::<Tag>(name).is_some()
        });
        checks.by_text(Tag::NAMES);
        let mut tables = KindNames::default();
        tables.set(Arc::new(Names::<Tag>::unique(["fast"])));
        let has = |kind, name| checks.has(&tables, kind, name);
        assert_eq!(has(ItemId::NAMES, "sword"), Some(true));
        assert_eq!(has(ItemId::NAMES, "shield"), Some(false));
        // A kind declared with no name holds none.
        assert_eq!(has(ActionId::NAMES, "sword"), Some(false));
        // A resolved kind reads the tables, here the tags'.
        assert_eq!(has(PerkId::NAMES, "fast"), Some(true));
        assert_eq!(has(PerkId::NAMES, "sword"), Some(false));
        assert_eq!(has(Tag::NAMES, "fast"), None);
        // A kind no module checks has no name.
        assert_eq!(has(Team::NAMES, "sword"), Some(false));
    }

    #[test]
    #[should_panic(expected = "the names of tag are declared, or checked otherwise, not both")]
    fn a_kind_is_not_declared_and_checked_otherwise() {
        let mut checks = NameChecks::default();
        checks.by_text(Tag::NAMES);
        checks.extend(Tag::NAMES, []);
    }

    #[test]
    #[should_panic(expected = "tag is checked one way")]
    fn a_kind_is_checked_once() {
        let mut checks = NameChecks::default();
        checks.extend(Tag::NAMES, []);
        checks.by_text(Tag::NAMES);
    }
}
