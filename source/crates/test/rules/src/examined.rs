//! What a rule read, so a rule that finds no breach shows it looked.

/// How many items a rule read, its files, crates, filters or citations: at least one, or the rule
/// examined nothing and fails, as a check that finds nothing proves it ran.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Examined(pub(crate) usize);
