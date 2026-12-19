use bevy::app::{App, Plugin, Update};
use bevy::asset::AssetServer;
use bevy::ecs::entity::Entity;
use bevy::ecs::query::Allow;
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::schedule::common_conditions::{not, resource_added, resource_exists};
use bevy::ecs::system::{Commands, Query, Res};
use bevy::picking::Pickable;
use campfire_common::DeclaredName;
use campfire_host::JoinState;
use campfire_mode::MatchPicks;
use campfire_sim::Unpredicted;

use crate::client_packages::ClientPackages;
use crate::ui_style::PanelRoot;
use crate::view::bar_homes::{BarHomes, BarSystems};
use crate::view::client_data::MatchBar;
use crate::view::client_data::bar_binding::{BarPlaces, BoundShortcuts};
use crate::view::shortcut_homes::{ShortcutHome, ShortcutHomes};
use crate::view::view_systems::ViewSystems;
use crate::window_layouts::drawn_layout::DrawnLayout;
use crate::window_layouts::drawn_window::DrawnWindow;
use crate::window_layouts::layout_fit::LayoutAnchor;
use crate::window_layouts::layout_sources::LayoutSources;

/// The control bar, of a mode whose HUD file gives one: the layout of the own player's pick of its
/// choice, or of no pick for a spectator, drawn on the window's bottom, whose windows the HUD's
/// parts move into as it lays, and the pick's powers' shortcut bar, in the window's bottom right
/// corner (02-engine-core.md, The control bar is a layout; 02-engine-core.md, The powers' shortcut
/// bar).
#[derive(Debug)]
pub(crate) struct ControlBarPlugin;

/// The bar is laid: its root and its layout's place among the binding's, and the root of its
/// shortcut bar's, with the value of the pick that names it. `ControlBarPlugin::lay` inserts it,
/// and runs only without it.
#[derive(Resource, Debug)]
struct BarLaid {
    root: Entity,
    layout: usize,
    shortcuts: Option<LaidShortcuts>,
}

/// A laid shortcut bar: its root, and the pick's value whose bar it is.
#[derive(Debug)]
struct LaidShortcuts {
    root: Entity,
    value: DeclaredName,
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
    /// spectator: its layout on the window's bottom, and the pick's shortcut bar's in its bottom
    /// right corner, each root passing the pointer, as its windows take it.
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
        let mut spawn = |laid, anchor| {
            let root = DrawnLayout::spawn(&mut commands, laid, sources);
            commands
                .entity(root)
                .insert((anchor, PanelRoot, Pickable::IGNORE));
            root
        };
        let root = spawn(&binding.layouts[layout].layout, LayoutAnchor::Bottom);
        let shortcuts = pick.and_then(|value| {
            let BoundShortcuts { layout, .. } = binding.shortcuts.get(value)?;
            Some(LaidShortcuts {
                root: spawn(layout, LayoutAnchor::BottomRight),
                value: value.clone(),
            })
        });
        commands.insert_resource(BarLaid {
            root,
            layout,
            shortcuts,
        });
    }

    /// Inserts the bar's homes and its shortcut bar's, their layouts' windows now spawned.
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
            beacon,
            diplomacy,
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
            beacon: window(*beacon),
            diplomacy: window(*diplomacy),
            texts: binding.texts.clone(),
        });
        if let Some(laid) = &laid.shortcuts {
            let bound = &binding.shortcuts[&laid.value];
            let drawn = layouts
                .get(laid.root)
                .expect("a laid shortcut bar is drawn");
            commands.insert_resource(ShortcutHomes {
                root: drawn.window(bound.root),
                buttons: (bound.buttons.iter())
                    .map(|places| ShortcutHome {
                        button: drawn.window(places.button),
                        frame: drawn.window(places.frame),
                    })
                    .collect(),
                actions: bound.actions.clone(),
            });
        }
    }
}
