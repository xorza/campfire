use bevy_app::App;
use bevy_time::TimePlugin;
use campfire_math::TickRate;
use campfire_net_core::{NetTick, TickInstant};
use campfire_net_replication::ConfirmedTickMap;
use campfire_net_replication::internals::replicon_app;
use campfire_net_timeline::TimelineRate;

use crate::interpolation_marker_plugin::InterpolationMarkerPlugin;
use crate::interpolation_plugin::InterpolationPlugin;
use crate::interpolation_registry_plugin::InterpolationRegistryPlugin;
use crate::interpolation_timeline::InterpolationTimeline;

/// A client's app of the delayed pipeline alone, the one a test of a rule builds: replicon's
/// client and server, the markers, the registry and the pipeline, its interpolation timeline at a
/// tick that no sync moves. A test registers its components and rules as an app does, and the
/// app's `finish` builds them.
#[derive(Debug)]
pub(crate) struct DelayedApp {
    tick: NetTick,
    tick_rate: Option<TickRate>,
}

impl DelayedApp {
    /// An app whose interpolation timeline stands at `tick`, with no rate of its ticks.
    pub(crate) const fn at(tick: NetTick) -> Self {
        Self {
            tick,
            tick_rate: None,
        }
    }

    /// Gives the app `tick_rate`, by which a sample knows the time between its two states.
    pub(crate) const fn tick_rate(mut self, tick_rate: TickRate) -> Self {
        self.tick_rate = Some(tick_rate);
        self
    }

    pub(crate) fn build(self) -> App {
        let mut app = replicon_app();
        app.add_plugins((
            TimePlugin,
            InterpolationMarkerPlugin,
            InterpolationRegistryPlugin,
            InterpolationPlugin,
        ));
        app.insert_resource(ConfirmedTickMap::default());
        if let Some(tick_rate) = self.tick_rate {
            app.insert_resource(TimelineRate(tick_rate));
        }
        app.insert_resource(InterpolationTimeline::at(TickInstant::from(self.tick)));
        app
    }
}
