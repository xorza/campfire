use bevy::app::{App, Plugin, Update};
use bevy::asset::AssetServer;
use bevy::ecs::entity::Entity;
use bevy::ecs::query::Allow;
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::schedule::common_conditions::{not, resource_added, resource_exists};
use bevy::ecs::system::{Commands, Query, Res};
use bevy::picking::Pickable;
use campfire_host::JoinState;
use campfire_mode::MatchPicks;
use campfire_sim::Unpredicted;

use crate::client_packages::ClientPackages;
use crate::view::bar_homes::{BarHomes, BarSystems};
use crate::view::client_data::MatchBar;
use crate::view::client_data::bar_binding::BarPlaces;
use crate::view::view_systems::ViewSystems;
use crate::window_layouts::drawn_layout::DrawnLayout;
use crate::window_layouts::drawn_window::DrawnWindow;
use crate::window_layouts::layout_fit::LayoutAnchor;
use crate::window_layouts::layout_sources::LayoutSources;

/// The control bar, of a mode whose HUD file gives one: the layout of the own player's pick of its
/// choice, or of no pick for a spectator, drawn on the window's bottom, whose windows the HUD's
/// parts move into as it lays (control-bar.md, The control bar is a layout).
#[derive(Debug)]
pub(crate) struct ControlBarPlugin;

/// The bar is laid: its root and its layout's place among the binding's. `ControlBarPlugin::lay`
/// inserts it, and runs only without it.
#[derive(Resource, Debug)]
struct BarLaid {
    root: Entity,
    layout: usize,
}

impl Plugin for ControlBarPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                Self::lay.run_if(not(resource_exists::<BarLaid>)),
                Self::home.run_if(resource_added::<BarLaid>),
            )
                .chain()
                .in_set(BarSystems)
                .after(ViewSystems),
        );
    }
}

impl ControlBarPlugin {
    /// Lays the bar once the own player's pick of its choice is known, or at once for a
    /// spectator: its layout on the window's bottom, its root passing the pointer, as its windows
    /// take it.
    fn lay(
        (bar, join): (Res<'_, MatchBar>, Res<'_, JoinState>),
        picks: Query<'_, '_, &MatchPicks, Allow<Unpredicted>>,
        (assets, packages): (Res<'_, AssetServer>, Res<'_, ClientPackages>),
        mut commands: Commands<'_, '_>,
    ) {
        let Some(binding) = &bar.0 else {
            return;
        };
        let pick = match join.player_slot() {
            Some(player_slot) => {
                let choices = &packages.packages.data().choices;
                let picks = picks.single().ok();
                match picks.and_then(|picks| picks.value(choices, player_slot, &binding.choice)) {
                    Some(value) => Some(value),
                    None => return,
                }
            }
            None if join.watched_teams().is_some() => None,
            None => return,
        };
        let layout = binding.layout_of(pick);
        let sources = LayoutSources::of(&packages, &assets);
        let root = DrawnLayout::spawn(&mut commands, &binding.layouts[layout].layout, sources);
        commands
            .entity(root)
            .insert((LayoutAnchor::Bottom, Pickable::IGNORE));
        commands.insert_resource(BarLaid { root, layout });
    }

    /// Inserts the bar's homes, its layout's windows now spawned.
    fn home(
        (bar, laid): (Res<'_, MatchBar>, Res<'_, BarLaid>),
        layouts: Query<'_, '_, &DrawnLayout>,
        windows: Query<'_, '_, &DrawnWindow>,
        mut commands: Commands<'_, '_>,
    ) {
        let binding = bar.0.as_ref().expect("a laid bar is bound");
        let bound = &binding.layouts[laid.layout];
        let drawn = layouts.get(laid.root).expect("a laid bar is drawn");
        let window = |place: usize| drawn.window(place);
        let text = |place: usize| {
            let drawn = windows
                .get(window(place))
                .expect("a layout's window is drawn");
            drawn.text().expect("a bound text window has a text").entity
        };
        let BarPlaces {
            panel,
            places,
            queue,
            site,
            site_text,
            site_cancel,
            funds,
            minimap,
            power_bar,
            idle_workers,
            perks,
        } = &bound.places;
        let [left, top, right, bottom] = bound.layout.windows()[*power_bar].rect.edges();
        commands.insert_resource(BarHomes {
            panel: window(*panel),
            places: places.iter().map(|&place| window(place)).collect(),
            queue: queue.iter().map(|&place| window(place)).collect(),
            site: window(*site),
            site_text: text(*site_text),
            site_cancel: window(*site_cancel),
            funds: text(*funds),
            minimap: window(*minimap),
            power_bar: window(*power_bar),
            power_bar_size: [f32::from(right - left), f32::from(bottom - top)],
            idle_workers: window(*idle_workers),
            perks: window(*perks),
        });
    }
}
