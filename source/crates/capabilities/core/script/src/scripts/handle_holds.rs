/// What a script handle holds, which says whether a value kept past its call, as a bot's memory,
/// may hold it (03-game-scripting.md, A bot names a unit by its id).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandleHolds {
    /// Data alone, which reads the same in any call: a point, a map's unit or marker, a player
    /// slot, a node of a data file.
    Data,
    /// A place in its call's view, or its call's own state, which no other call reads.
    Call,
}
