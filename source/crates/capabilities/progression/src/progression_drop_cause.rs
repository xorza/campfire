/// Why an order of progression is dropped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProgressionDropCause {
    /// None of its units is one its player controls that learns, or its player holds no place
    /// in the match.
    NoUnit,
    /// A learn of a slot its unit lacks, with no point, or at a level short of the next rank's.
    NotLearnable,
    /// A learn of a perk the mode lacks.
    NoPerk,
    /// A learn of a perk its player holds, is barred from, cannot pay, or lacks the level or the
    /// perks for.
    PerkRefused,
}
