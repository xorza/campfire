/// What a start a unit may make costs its player as it stands: whether its player's resources
/// afford it, or it waits for them (04-capabilities/production.md, A computer side's team waits for its money).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StartCost {
    Afforded,
    Short,
}
