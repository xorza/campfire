use campfire_client_files::ByState;

/// The state a window draws: its own, disabled, or highlighted under the pointer, as a button
/// alone takes it (02-engine-core.md, What a window draws).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum WindowState {
    Enabled,
    Disabled,
    Hilite,
}

impl WindowState {
    /// What `states` holds of the state.
    pub(crate) const fn of<T>(self, states: &ByState<T>) -> &T {
        match self {
            Self::Enabled => &states.enabled,
            Self::Disabled => &states.disabled,
            Self::Hilite => &states.hilite,
        }
    }
}
