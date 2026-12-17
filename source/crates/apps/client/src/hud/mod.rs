use bevy::app::{App, Plugin, Startup, Update};
use bevy::asset::{Assets, Handle};
use bevy::color::Color;
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::schedule::common_conditions::{not, resource_added, resource_exists};
use bevy::ecs::system::{Commands, Res, ResMut};
use bevy::image::Image;
use bevy::mesh::{Mesh, Meshable};
use bevy::pbr::StandardMaterial;
use bevy::shape::{Annulus, Plane3d};
use campfire_client_files::{HitMark, ShownBars};
use campfire_names::MatchNames;
use campfire_sim::MatchRate;

use crate::hud::gauge::GaugeKind;
use crate::hud::gauged::Gauged;
use crate::hud::level_badges::LevelBadges;
use crate::hud::marked_units::MarkedUnits;
use crate::hud::path_marks::PathMarks;
use crate::hud::promotion_marks::PromotionMarks;
use crate::hud::ring::Ring;
use crate::hud::tag_icons::TagIcons;
use crate::hud::unit_ring::{RING_WIDTH, UnitRing};
use crate::selection::SelectionSystems;
use crate::view::match_hud::MatchHud;
use crate::view::view_systems::ViewSystems;

mod gauge;
mod gauged;
mod level_badges;
mod marked_units;
mod path_marks;
mod promotion_marks;
mod ring;
mod tag_icons;
mod unit_ring;

/// Makes the match readable with plain shapes over the drawings: a bar of the life over every unit
/// with one, or, as the mode's HUD file says, over the selected and the pointed alone, beside it
/// the icon of the unit's level the HUD file gives (02-engine-core.md, A level shows its icon);
/// under the own avatar's, its other pools, a gold mark over each ability it may learn a rank of,
/// its cooldowns, a tick for each rank of an ability that ranks up, bright once learned, and a tick
/// for each charge of an ability with charges, bright while held and filling while it comes back; a
/// ring where each hit lands; and one overlay of rings under units, one under each unit the player
/// selected and a wider one under the unit the own avatar attacks; the path of each selected
/// unit of the player's on waypoints, while the waypoints' modifier is held; and the mark the HUD
/// file gives a unit whose level rose (02-engine-core.md, A level's rise shows over its unit). It
/// reads the sim's components and changes none, and keeps its own on its drawings.
#[derive(Debug)]
pub(crate) struct HudPlugin;

/// Whether the client's side regards a unit's team as friendly.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Allegiance {
    Own,
    Other,
}

/// The meshes and materials of the gauges and rings.
#[derive(Resource, Debug)]
struct HudPalette {
    quad: Handle<Mesh>,
    /// A flat ring whose outer radius is 1, which a hit's ring scales to its unit's reach.
    ring: Handle<Mesh>,
    /// A flat ring whose inner radius is 1, which a unit's ring scales to the unit's reach.
    unit_ring: Handle<Mesh>,
    back: Handle<StandardMaterial>,
    friend: Handle<StandardMaterial>,
    foe: Handle<StandardMaterial>,
    resource: Handle<StandardMaterial>,
    cooldown: Handle<StandardMaterial>,
    learnable: Handle<StandardMaterial>,
    hit: Handle<StandardMaterial>,
    target: Handle<StandardMaterial>,
    selected: Handle<StandardMaterial>,
}

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, Self::set_palette);
        app.init_resource::<MarkedUnits>();
        app.add_systems(
            Update,
            (
                MarkedUnits::mark_selected,
                Gauged::take_down_torn,
                Gauged::regauge,
                Gauged::reside,
                TagIcons::load
                    .run_if(resource_exists::<MatchHud>)
                    .run_if(resource_exists::<MatchNames>)
                    .run_if(resource_exists::<MatchRate>)
                    .run_if(not(resource_exists::<TagIcons>)),
                Gauged::add,
                Gauged::show_selected.run_if(Self::shows_selected),
                PromotionMarks::load.run_if(resource_added::<MatchHud>),
                PromotionMarks::show.run_if(resource_exists::<PromotionMarks>),
                Gauged::face_camera,
                Ring::mark_hits.run_if(Self::marks_hits),
                Gauged::fill,
                LevelBadges::load
                    .run_if(resource_exists::<MatchHud>)
                    .run_if(not(resource_exists::<LevelBadges>)),
                LevelBadges::fit
                    .run_if(resource_exists::<LevelBadges>)
                    .run_if(resource_exists::<Assets<Image>>),
                LevelBadges::show.run_if(resource_exists::<LevelBadges>),
                TagIcons::fit
                    .run_if(resource_exists::<TagIcons>)
                    .run_if(resource_exists::<Assets<Image>>),
                TagIcons::show.run_if(resource_exists::<TagIcons>),
                Ring::widen,
                UnitRing::mark,
                PathMarks::show,
            )
                .chain()
                .after(ViewSystems)
                .after(SelectionSystems),
        );
    }
}

impl HudPlugin {
    fn set_palette(
        mut commands: Commands<'_, '_>,
        mut meshes: ResMut<'_, Assets<Mesh>>,
        mut materials: ResMut<'_, Assets<StandardMaterial>>,
    ) {
        let mut flat = |color: Color| {
            materials.add(StandardMaterial {
                base_color: color,
                unlit: true,
                ..StandardMaterial::default()
            })
        };
        commands.insert_resource(HudPalette {
            quad: meshes.add(Plane3d::default().mesh().size(1.0, 1.0)),
            ring: meshes.add(Annulus::new(0.8, 1.0).mesh()),
            unit_ring: meshes.add(Annulus::new(1.0, 1.0 + RING_WIDTH).mesh()),
            back: flat(Color::srgb(0.1, 0.1, 0.12)),
            friend: flat(Color::srgb(0.3, 0.85, 0.35)),
            foe: flat(Color::srgb(0.9, 0.3, 0.25)),
            resource: flat(Color::srgb(0.3, 0.55, 1.0)),
            cooldown: flat(Color::srgb(0.9, 0.9, 0.9)),
            learnable: flat(Color::srgb(1.0, 0.72, 0.1)),
            hit: flat(Color::srgb(1.0, 0.8, 0.3)),
            target: flat(Color::srgb(1.0, 0.35, 0.2)),
            selected: flat(Color::srgb(0.3, 0.95, 0.4)),
        });
    }

    /// Whether the mode's HUD file shows the bars of the selected and the pointed units alone.
    fn shows_selected(hud: Res<'_, MatchHud>) -> bool {
        hud.0.bars == ShownBars::Selected
    }

    /// Whether the mode's HUD file marks a hit with a ring (02-engine-core.md, The mode chooses its
    /// hit mark).
    fn marks_hits(hud: Res<'_, MatchHud>) -> bool {
        hud.0.hit_mark == HitMark::Ring
    }
}

impl HudPalette {
    /// The material a gauge of `kind` fills with, for a unit of `allegiance`.
    const fn fill(&self, kind: GaugeKind, allegiance: Allegiance) -> &Handle<StandardMaterial> {
        match (kind, allegiance) {
            (GaugeKind::Life { .. }, Allegiance::Own) => &self.friend,
            (GaugeKind::Life { .. }, Allegiance::Other) => &self.foe,
            (GaugeKind::Pool { .. }, _) => &self.resource,
            (GaugeKind::Learnable { .. }, _) => &self.learnable,
            (GaugeKind::Cooldown { .. } | GaugeKind::Rank { .. } | GaugeKind::Charge { .. }, _) => {
                &self.cooldown
            }
        }
    }
}
