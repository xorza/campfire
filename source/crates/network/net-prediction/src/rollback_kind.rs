use bevy_reflect::Reflect;

/// What a rollback is for, which sets what it does to the locally predicted entities a rollback
/// would otherwise despawn or protect.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Reflect)]
pub(crate) enum RollbackKind {
    /// A mismatch, or the policy's rollback on each new confirmed state.
    #[default]
    Policy,
    /// A timeline switch: a replay from confirmed data that keeps spawn protections.
    Switch,
    /// An app's one-shot reconcile, as a late-join snapshot: it ends every spawn protection.
    Snapshot,
}
