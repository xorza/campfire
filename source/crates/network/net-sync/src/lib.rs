//! Clock sync between peers: the latency estimate from the packet session's RTT samples, the remote
//! timeline, and the controller that keeps a local timeline on it (11-net-stack/layering.md, The
//! link estimator and the timeline controller stay in `net-sync`).

#![expect(
    clippy::type_complexity,
    reason = "a Bevy query names its data and its filters in one type"
)]

mod client_sync_plugin;
mod client_sync_plugins;
mod deficit;
#[cfg(feature = "internals")]
mod fixtures;
mod input_delay_setup;
mod input_timeline_setup;
mod link_estimate;
mod link_estimator;
mod link_estimator_plugin;
mod link_estimator_setup;
mod link_timing;
mod local_timeline_sync;
mod local_timeline_sync_plugin;
mod remote_timeline;
mod rtt_estimator_ewma;
mod sync_adjustment;
mod sync_controller;
mod sync_plugins;
mod sync_setup;
mod sync_systems;
mod synced_local_timeline;
mod timeline_hold;
mod timeline_sync_plugin;
mod timeline_vitals;

pub use crate::client_sync_plugins::ClientSyncPlugins;
pub use crate::deficit::Deficit;
pub use crate::input_delay_setup::InputDelaySetup;
pub use crate::input_timeline_setup::InputTimelineSetup;
pub use crate::link_estimate::LinkEstimate;
pub use crate::link_estimator::LinkEstimator;
pub use crate::link_estimator_setup::LinkEstimatorSetup;
pub use crate::local_timeline_sync::LocalTimelineSync;
pub use crate::remote_timeline::RemoteTimeline;
pub use crate::remote_timeline::RemoteTimelineSetup;
pub use crate::sync_adjustment::SyncAdjustment;
pub use crate::sync_controller::SyncController;
pub use crate::sync_plugins::SyncPlugins;
pub use crate::sync_setup::SyncMargins;
pub use crate::sync_setup::SyncSetup;
pub use crate::sync_systems::SyncSystems;
pub use crate::synced_local_timeline::SyncedLocalTimeline;
pub use crate::timeline_hold::TimelineHold;
pub use crate::timeline_vitals::TimelineSection;

/// What the tests and benches of the layers above share: this layer's stack, test protocol,
/// fixtures and measurements.
#[cfg(feature = "internals")]
pub mod internals {
    pub use crate::fixtures::sync_layer::{SyncLayer, SyncStack, input_timeline_is_synced};
}
