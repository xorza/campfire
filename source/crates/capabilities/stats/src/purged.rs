use campfire_values::{ModifierId, Tag, TagSet};

/// What a purge ends of a carrier's modifiers: those that grant a tag, or a modifier by its id
/// (04-capabilities/actions.md, A purge spares what is held; 04-capabilities/actions.md, A purge
/// may name its modifier).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Purged {
    Tag(Tag),
    Modifier(ModifierId),
}

impl Purged {
    /// Whether it ends the instances of the modifier `id`, whose tags are `tags`.
    pub(crate) fn ends(self, id: ModifierId, tags: TagSet) -> bool {
        match self {
            Self::Tag(tag) => tags.contains(tag),
            Self::Modifier(purged) => id == purged,
        }
    }
}
