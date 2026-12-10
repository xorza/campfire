use bevy_app::App;
use campfire_net_replication::ReplicationKind;

/// How a rule member's confirmed history is written.
#[derive(Debug, Clone, Copy)]
pub(crate) enum MemberMode {
    /// A component no network replicates: it holds no confirmed history.
    Local,
    /// A replicated component, whole or as diffs.
    Replicated(HistoryFns),
}

/// What a replicated member writes its confirmed history with, each installed once for its
/// component: the system that maintains the history, on an app that runs the delayed pipeline,
/// and the receive fns under the interpolation markers.
#[derive(Debug, Clone, Copy)]
pub(crate) struct HistoryFns {
    /// How the component replicates, which one component does one way.
    pub(crate) replication: ReplicationKind,
    pub(crate) install_history: fn(&mut App),
    pub(crate) register_markers: fn(&mut App),
}

impl MemberMode {
    pub(crate) const fn replication(self) -> Option<ReplicationKind> {
        match self {
            Self::Local => None,
            Self::Replicated(fns) => Some(fns.replication),
        }
    }
}
