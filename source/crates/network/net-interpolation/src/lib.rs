//! Delayed interpolation of replicated components: a rule keeps a history of a component's received
//! values and writes the value at the interpolation timeline.

#![expect(
    clippy::type_complexity,
    reason = "a Bevy query names its data and its filters in one type"
)]

mod app_interpolation_ext;
#[cfg(feature = "internals")]
pub mod bench;
#[cfg(feature = "internals")]
mod fixtures;
mod history_receive;
mod history_seed;
mod interpolate;
mod interpolation_bundle;
mod interpolation_fn;
mod interpolation_holders;
mod interpolation_marker_plugin;
mod interpolation_mode;
mod interpolation_phase_systems;
mod interpolation_plugin;
mod interpolation_plugins;
mod interpolation_registration_ext;
mod interpolation_registry;
mod interpolation_registry_plugin;
mod interpolation_rule;
mod interpolation_setup;
mod interpolation_systems;
mod interpolation_timeline;
mod interpolation_timeline_plugin;
mod pending_diffs;
mod sample_ticks;

pub use crate::app_interpolation_ext::AppInterpolationExt;
pub use crate::interpolation_bundle::{BundleShape, InterpolationBundle};
pub use crate::interpolation_fn::{ComponentShape, InterpolationFn, IntoCxLerpFn, IntoLerpFn};
pub use crate::interpolation_marker_plugin::InterpolationMarkerPlugin;
pub use crate::interpolation_mode::InterpolationMode;
pub use crate::interpolation_plugins::InterpolationPlugins;
pub use crate::interpolation_registration_ext::InterpolationRegistrationExt;
pub use crate::interpolation_registry::InterpolationRegistry;
pub use crate::interpolation_registry_plugin::InterpolationRegistryPlugin;
pub use crate::interpolation_rule::InterpolationRule;
pub use crate::interpolation_setup::InterpolationSetup;
pub use crate::interpolation_systems::InterpolationSystems;
pub use crate::interpolation_timeline::InterpolationTimeline;

/// What the tests and benches of the layers above share: this layer's stack, test protocol,
/// fixtures and measurements.
#[cfg(feature = "internals")]
pub mod internals {
    pub use crate::fixtures::interpolation_layer::{
        InterpolationLayer, InterpolationStack, interpolation_timeline_is_synced,
    };
    pub use crate::fixtures::protocol::{CompCustomInterp, CompFull, InterpolationProtocolPlugin};
}
