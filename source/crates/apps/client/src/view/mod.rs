use bevy::app::{App, FixedPostUpdate, Plugin, Startup, Update};
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::schedule::common_conditions::resource_changed;
use campfire_stats::Level;

use crate::engine_text::EngineText;
use crate::view::effects::EffectSystems;
use crate::view::ghost::Ghost;
use crate::view::guise::Guise;
use crate::view::level_rise::{LevelRise, SeenLevel};
use crate::view::match_colors::MatchColors;
use crate::view::match_scene::MatchScene;
use crate::view::model_scenes::ModelScenes;
use crate::view::shot_drawings::ShotDrawings;
use crate::view::shot_stand_ins::ShotStandIns;
use crate::view::trailing::Trailing;
use crate::view::unit_drawings::UnitDrawings;
use crate::view::unit_looks::look_scenes::LookScenes;
use crate::view::view_clock::ViewClockPlugin;
use crate::view::view_systems::{DrawSystems, ViewSystems};

pub(crate) mod area_view;
pub(crate) mod bar_homes;
pub(crate) mod camera_rig;
pub(crate) mod captions;
pub(crate) mod client_data;
pub(crate) mod clip_clock;
pub(crate) mod drawing;
pub(crate) mod drawing_sway;
pub(crate) mod dying;
pub(crate) mod effects;
pub(crate) mod file_material;
pub(crate) mod fire_seen;
pub(crate) mod float_num;
pub(crate) mod fog;
pub(crate) mod footprint;
pub(crate) mod ghost;
pub(crate) mod glide;
pub(crate) mod ground_decals;
pub(crate) mod ground_heights;
pub(crate) mod guise;
pub(crate) mod homed;
pub(crate) mod level_rise;
pub(crate) mod look;
pub(crate) mod look_clips;
pub(crate) mod look_states;
pub(crate) mod map_metric;
pub(crate) mod match_colors;
pub(crate) mod match_hud;
pub(crate) mod match_picking;
pub(crate) mod match_scene;
pub(crate) mod match_selecting;
pub(crate) mod minimap;
pub(crate) mod model_scenes;
pub(crate) mod new_cues;
pub(crate) mod node_mask;
pub(crate) mod package_source;
pub(crate) mod palette;
pub(crate) mod pixel_scale;
pub(crate) mod player_camera;
pub(crate) mod producer_doors;
pub(crate) mod saved_views;
pub(crate) mod scene_camera;
pub(crate) mod scene_lights;
pub(crate) mod scene_view;
pub(crate) mod screen_fade;
pub(crate) mod shortcut_homes;
pub(crate) mod shot_drawings;
pub(crate) mod shot_dress;
pub(crate) mod shot_frame;
pub(crate) mod shot_heading;
pub(crate) mod shot_stand_ins;
pub(crate) mod sounds;
pub(crate) mod step_clock;
pub(crate) mod system_id;
pub(crate) mod tag_marks;
pub(crate) mod terrain_meshes;
pub(crate) mod terrain_view;
pub(crate) mod trailing;
pub(crate) mod unit_drawings;
pub(crate) mod unit_looks;
pub(crate) mod unit_models;
pub(crate) mod view_clock;
pub(crate) mod view_console;
pub(crate) mod view_dice;
pub(crate) mod view_shake;
pub(crate) mod view_systems;
pub(crate) mod view_tremor;
pub(crate) mod weapon_clips;
pub(crate) mod wearer;
pub(crate) mod weather_fall;
pub(crate) mod wheel_pose;
pub(crate) mod worn;

/// Draws the match: the map's lights, its ground as a plane over its bounds where no terrain draws
/// it, a capsule for every unit the client holds, colored by team, a projectile's models turned
/// along its flight or a ball, and a disc for every area, each moving smoothly between the places
/// the sim gives it; a unit in its attack's windup leans towards its target. Each unit's drawing is
/// a tree under a root on the ground, which glides, and which the unit's despawn takes along.
#[derive(Debug)]
pub(crate) struct ViewPlugin;

impl Plugin for ViewPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(ViewClockPlugin);
        app.insert_resource(EngineText::english());
        app.init_resource::<ModelScenes>();
        app.init_resource::<LookScenes>();
        app.init_resource::<ShotStandIns>();
        app.add_systems(Startup, MatchScene::set);
        app.add_systems(
            Update,
            MatchScene::recolor.run_if(resource_changed::<MatchColors>),
        );
        app.add_systems(FixedPostUpdate, UnitDrawings::step);
        app.configure_sets(Update, DrawSystems.in_set(ViewSystems));
        app.add_systems(Update, Guise::wear.before(DrawSystems).in_set(ViewSystems));
        app.add_systems(
            Update,
            (UnitDrawings::draw_new, ShotDrawings::draw_new)
                .chain()
                .in_set(DrawSystems),
        );
        app.add_systems(
            Update,
            (
                (
                    UnitDrawings::mourn,
                    UnitDrawings::follow,
                    ShotDrawings::head,
                )
                    .chain()
                    // A chassis rides by the glide its drawing follows this frame.
                    .before(EffectSystems::Play),
                // A glide places its drawing by the pose its chassis took this frame, before the
                // effects draw at it.
                (UnitDrawings::glide, UnitDrawings::lean)
                    .chain()
                    .after(EffectSystems::Play)
                    .before(EffectSystems::Show),
            )
                .chain()
                .after(DrawSystems)
                .in_set(ViewSystems),
        );
        app.add_observer(MatchScene::show_end);
        app.add_observer(UnitDrawings::hide);
        app.add_observer(UnitDrawings::unhide);
        app.add_observer(Ghost::leave);
        app.add_systems(Update, (Ghost::forget_dying, Ghost::clear, Trailing::end));
        app.add_message::<LevelRise>();
        app.register_required_components::<Level, SeenLevel>();
        app.add_systems(
            Update,
            LevelRise::see.after(DrawSystems).in_set(ViewSystems),
        );
    }
}
