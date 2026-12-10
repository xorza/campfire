use bevy_app::App;
use campfire_net_core::RegistrySeal;

use crate::pending_installs::PendingInstalls;

/// What a registry of rules keeps of its registrations: what each adds to the app once every
/// plugin is in, and the seal that refuses a registration after it, as it would install nothing.
/// Each method takes the registry's name, for its seal's messages.
#[derive(Debug, Default)]
pub struct RuleInstalls {
    pending: PendingInstalls,
    seal: RegistrySeal<()>,
}

impl RuleInstalls {
    /// # Panics
    ///
    /// When the registry `name` is sealed.
    pub fn assert_open(&self, name: &str) {
        self.seal.assert_open(name);
    }

    /// Queues `install` after those queued before.
    ///
    /// # Panics
    ///
    /// When the registry `name` is sealed.
    pub fn defer(&mut self, name: &str, install: impl FnOnce(&mut App) + Send + Sync + 'static) {
        self.assert_open(name);
        self.pending.push(install);
    }

    /// The installs queued since the last take, for the registry to run into its app.
    #[must_use]
    pub fn take(&mut self) -> PendingInstalls {
        self.pending.take()
    }

    /// Seals the registry `name`, once.
    pub fn seal(&mut self, name: &str) {
        self.seal.seal(name, ());
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use crate::rule_installs::RuleInstalls;

    impl RuleInstalls {
        /// Whether the registry sealed, for a test of the plugin that seals it.
        pub const fn is_sealed(&self) -> bool {
            self.seal.is_sealed()
        }
    }
}

#[cfg(test)]
mod tests;
