use bevy_app::App;
use bevy_ecs::query::ArchetypeFilter;
use campfire_net_replication::ComponentTypeId;
use campfire_net_replication::HistoryComponent;

use crate::archetype_set::RuleFilter;
use crate::frame_interpolation_history::FrameInterpolationHistory;
use crate::frame_registry::{self, FrameRegistry, RegisteredFrameRule};
use crate::frame_rule::FrameRule;
use crate::frame_systems::{install_frame_history, install_visual_write};

/// The frame rules of an app.
pub trait AppFrameInterpolationExt {
    /// Registers `rule`, which shows `C` through `V`, on the archetypes `F` matches, built as the
    /// app finishes its plugins, when each component's frame source is known.
    ///
    /// # Panics
    ///
    /// When `V` is `C`, which keeps the simulated value, when `C` is shown through another
    /// visual, or `V` shows another component, or after the app finished its plugins.
    fn register_frame_rule<C, V, F>(&mut self, rule: FrameRule<C, V>) -> &mut Self
    where
        C: HistoryComponent,
        V: HistoryComponent,
        F: ArchetypeFilter + 'static;
}

impl AppFrameInterpolationExt for App {
    fn register_frame_rule<C, V, F>(&mut self, rule: FrameRule<C, V>) -> &mut Self
    where
        C: HistoryComponent,
        V: HistoryComponent,
        F: ArchetypeFilter + 'static,
    {
        assert_ne!(
            ComponentTypeId::of::<C>(),
            ComponentTypeId::of::<V>(),
            "{} is shown through itself, which keeps the simulated value",
            core::any::type_name::<C>()
        );
        let filter = RuleFilter::of::<F>(self.world_mut());
        let live = self.world_mut().register_component::<C>();
        let history = self
            .world_mut()
            .register_component::<FrameInterpolationHistory<C>>();
        let mut registry = frame_registry::open(self);
        registry.record_visual::<C, V>(history);
        registry.defer(move |app: &mut Self| {
            let mut registry = app.world_mut().resource_mut::<FrameRegistry>();
            let source = registry.source(&ComponentTypeId::of::<C>());
            let source = source.map(|source| (source.component_id, source.samples::<C>()));
            let installs_history = registry.install_history_once::<C>();
            let id = registry.insert_rule(RegisteredFrameRule {
                component: ComponentTypeId::of::<C>(),
                live_component_id: live,
                priority: rule.priority,
                writes: rule.map.is_some(),
                filter,
            });
            if installs_history {
                install_frame_history::<C>(app);
            }
            if let Some(map) = rule.map {
                install_visual_write::<C, V>(app, id, map, source);
            }
        });
        self
    }
}
