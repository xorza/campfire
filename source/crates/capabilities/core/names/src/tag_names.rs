use std::sync::Arc;

use campfire_values::{EngineTag, Names, Tag, TagSet, UnknownName};

/// The match's tags as a filter reads them: each tag's name, the engine's first, and the engine's
/// tags that a filter selects only when it names one.
#[derive(Debug, Clone, Default)]
pub struct TagNames {
    names: Arc<Names<Tag>>,
    named_only: TagSet,
}

impl TagNames {
    /// The engine's tags `engine`, at their places, and no other.
    pub fn new(engine: &[EngineTag]) -> Self {
        let named_only = engine
            .iter()
            .filter(|tag| tag.properties().is_named_only())
            .map(|tag| tag.tag())
            .collect();
        Self {
            names: Arc::new(Names::unique(engine.iter().map(|tag| tag.name()))),
            named_only,
        }
    }

    /// The tags' names.
    pub const fn names(&self) -> &Arc<Names<Tag>> {
        &self.names
    }

    /// The tags' names, to add one to, which no other holds yet.
    pub fn names_mut(&mut self) -> &mut Names<Tag> {
        Arc::get_mut(&mut self.names).expect("the tags grow before their names are shared")
    }

    /// The tag named `name`.
    pub fn named(&self, name: &str) -> Option<Tag> {
        self.names.named(name)
    }

    /// The tag named `name`; an error for a name the match does not have.
    pub fn try_named(&self, name: &str) -> Result<Tag, UnknownName> {
        self.names.try_named(name)
    }

    /// The engine's tags that a filter selects only when it names one.
    pub const fn named_only(&self) -> TagSet {
        self.named_only
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use std::sync::Arc;

    use crate::tag_names::TagNames;

    impl TagNames {
        /// Its names, copied when another holds them, so a test grows the tags of a match built
        /// before it.
        pub fn unshare(&mut self) {
            Arc::make_mut(&mut self.names);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::tag_names::TagNames;

    #[test]
    fn its_names_grow_while_it_holds_them_alone_and_a_test_copies_those_it_shares() {
        let mut tags = TagNames::new(&[]);
        let bunker = tags.names_mut().add("bunker");
        assert_eq!(tags.named("bunker"), Some(bunker));
        let shared = tags.clone();
        tags.unshare();
        let tower = tags.names_mut().add("tower");
        assert_eq!(tags.named("tower"), Some(tower));
        assert_eq!(shared.named("tower"), None);
        assert_eq!(shared.named("bunker"), Some(bunker));
    }

    #[test]
    #[should_panic(expected = "the tags grow before their names are shared")]
    fn its_names_do_not_grow_while_another_holds_them() {
        let mut tags = TagNames::new(&[]);
        let _shared = tags.clone();
        tags.names_mut();
    }
}
