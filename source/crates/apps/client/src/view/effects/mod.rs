use bevy::app::{App, FixedPostUpdate, Plugin, Startup, Update};
use bevy::asset::{AssetPath, AssetServer, Assets, Handle};
use bevy::camera::visibility::Visibility;
use bevy::ecs::change_detection::{DetectChanges, DetectChangesMut};
use bevy::ecs::entity::Entity;
use bevy::ecs::schedule::common_conditions::{not, resource_exists};
use bevy::ecs::schedule::{IntoScheduleConfigs, SystemSet};
use bevy::ecs::system::{Commands, Query, Res, ResMut, SystemParam};
use bevy::image::{Image, ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
use bevy::light::PointLight;
use bevy::pbr::StandardMaterial;
use bevy::transform::components::Transform;
use bevy::world_serialization::WorldAssetRoot;
use campfire_client_files::{Blend, TerrainFile};
use campfire_names::MatchNames;
use campfire_sim::MatchRate;
use campfire_units::TypeOriginBook;
use campfire_values::PackagePath;

use crate::view::client_data::ClientLoad;
use crate::view::effects::beam_run::BeamRun;
use crate::view::effects::chassis_run::ChassisRun;
use crate::view::effects::damage_run::DamageRun;
use crate::view::effects::death_plays::DeathsUnderWay;
use crate::view::effects::drawing_follows::DrawingFollows;
use crate::view::effects::effect_book::{DrawGroup, EffectBook};
use crate::view::effects::effect_plays::{EffectPlays, PlaySources};
use crate::view::effects::effect_steps::EffectSteps;
use crate::view::effects::fall_run::FallRun;
use crate::view::effects::group_mesh::{
    BeamMeshes, GroupKind, GroupMesh, ParticleMeshes, ScorchMesh, StreamMeshes, TracerMesh,
    TrackMeshes,
};
use crate::view::effects::muzzle_flashes::MuzzleFlashes;
use crate::view::effects::particle_run::ParticleRun;
use crate::view::effects::pulse_run::{PulseDraw, PulseLight, PulseRun};
use crate::view::effects::scorch_run::ScorchRun;
use crate::view::effects::seen_deaths::SeenDeaths;
use crate::view::effects::smudge_material::{SmudgeMaterial, SmudgeMaterialPlugin};
use crate::view::effects::state_run::StateRun;
use crate::view::effects::stream_run::StreamRun;
use crate::view::effects::tracer_run::TracerRun;
use crate::view::effects::track_run::TrackRun;
use crate::view::effects::tread_run::TreadRun;
use crate::view::effects::wreck_run::WreckRun;
use crate::view::file_material::{FileBlend, FileMaterial, FileMaterialPlugin};
use crate::view::fire_seen::{FireSeen, SeenShots, SightSystems};
use crate::view::ground_heights::GroundHeights;
use crate::view::match_colors::Paint;
use crate::view::model_scenes::ModelScenes;
use crate::view::package_source::PackageAssets;
use crate::view::unit_models::DressSystems;
use crate::view::view_shake::ViewShake;
use crate::view::view_systems::{DrawSystems, ViewSystems};

pub(crate) mod beam_run;
pub(crate) mod chassis_run;
pub(crate) mod damage_run;
mod death_plays;
mod drawing_follows;
mod drives;
pub(crate) mod effect_book;
pub(crate) mod effect_plays;
mod effect_steps;
pub(crate) mod fall_run;
mod fire_plays;
pub(crate) mod ground_lattice;
pub(crate) mod group_mesh;
pub(crate) mod muzzle_flashes;
mod orbit_beams;
pub(crate) mod particle_quads;
pub(crate) mod particle_run;
mod pulse_run;
mod scorch_run;
pub(crate) mod seen_deaths;
mod smudge_material;
mod state_run;
pub(crate) mod stream_run;
pub(crate) mod topple_plays;
mod tracer_run;
pub(crate) mod track_run;
pub(crate) mod tread_run;
pub(crate) mod type_way;
pub(crate) mod wreck_run;

/// Steps and draws the match's effects (12-client.md, Particles run on the CPU and draw as
/// billboards of the one material). What it plays is a resource each, of the mode's own package's
/// effects file: its book, the plays of its types and actions, and each run, which its load
/// inserts together, or none of in a mode of no effects (12-client.md, A client module
/// list).
#[derive(Debug)]
pub(crate) struct EffectsPlugin;

/// The effects' systems: the load of the mode's effects, at the start, and each frame the play of
/// them and then their show at the drawings' places, each of which runs in a match that loaded
/// any, so no system of it asks whether they are there.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum EffectSystems {
    Load,
    Play,
    Show,
}

/// What a wreck is spawned by: the commands, the models' scenes and the assets they load through.
#[derive(SystemParam)]
struct WreckSpawns<'w, 's> {
    commands: Commands<'w, 's>,
    scenes: ResMut<'w, ModelScenes>,
    assets: Res<'w, AssetServer>,
}

/// A track's and a scorch's lift over the ground's quads, past the overlays' 1, so they draw over
/// them where they share a depth with them.
const MARK_BIAS: i32 = 2;

/// The draws a particle run makes from, the same in every match.
const SEED: u64 = 0x5EED_5EED_5EED_5EED;

impl Plugin for EffectsPlugin {
    fn build(&self, app: &mut App) {
        FileMaterialPlugin::require(app);
        app.add_plugins(SmudgeMaterialPlugin);
        app.init_resource::<MuzzleFlashes>();
        app.init_resource::<SeenShots>();
        app.init_resource::<SeenDeaths>();
        app.add_observer(SeenDeaths::see);
        app.add_systems(Startup, Self::load.in_set(EffectSystems::Load));
        app.add_systems(FixedPostUpdate, FireSeen::see_predicted);
        app.configure_sets(
            Update,
            (
                SightSystems.after(DrawSystems).in_set(ViewSystems),
                (EffectSystems::Play, EffectSystems::Show)
                    .chain()
                    .run_if(resource_exists::<EffectBook>),
            ),
        );
        app.add_systems(
            Update,
            (FireSeen::see_received, FireSeen::see_defenses).in_set(SightSystems),
        );
        // A shot shows its flash over its state's nodes, as Zero Hour sets the state of the shot
        // before its weapon fires (`AIAttackFireWeaponState::update`).
        app.add_systems(
            Update,
            (
                Self::fire,
                MuzzleFlashes::hide_ended,
                Self::redraw_revived,
                SeenDeaths::drop_unplayed.run_if(not(resource_exists::<EffectBook>)),
                (
                    WreckRun::follow_stage.run_if(resource_exists::<MatchRate>),
                    Self::play_fires,
                    Self::play_deaths,
                    Self::fly,
                    Self::follow,
                    Self::drive,
                    Self::run_states,
                    Self::run_damage,
                    Self::step,
                )
                    .chain()
                    .in_set(EffectSystems::Play),
                (
                    Self::light,
                    Self::draw,
                    Self::draw_tracers,
                    Self::draw_scorches.run_if(resource_exists::<ScorchRun>),
                    Self::stand_orbits,
                    Self::draw_beams,
                )
                    .chain()
                    .in_set(EffectSystems::Show),
            )
                .chain()
                .after(SightSystems)
                .after(DressSystems)
                .in_set(ViewSystems),
        );
    }
}

impl EffectsPlugin {
    /// Reads the mode's effects, gives each draw group its material, of its texture or the
    /// smudges', and inserts the book, the plays and each run; none of them for a mode of no
    /// effects.
    fn load(
        (load, origins, names): (
            Res<'_, ClientLoad>,
            Res<'_, TypeOriginBook>,
            Res<'_, MatchNames>,
        ),
        assets: Res<'_, AssetServer>,
        (mut materials, mut smudges): (
            ResMut<'_, Assets<FileMaterial>>,
            ResMut<'_, Assets<SmudgeMaterial>>,
        ),
        mut commands: Commands<'_, '_>,
    ) {
        let Some(file) = &load.effects else {
            return;
        };
        let book = EffectBook::new(file);
        let looks = load.packages.first().map(|package| &package.units);
        let plays = looks.map_or_else(EffectPlays::default, |looks| {
            EffectPlays::of(PlaySources {
                book: &book,
                looks,
                origins: &origins,
                names: &names,
            })
        });
        let meshes: Vec<GroupMesh> = book
            .groups()
            .iter()
            .map(|group| match group {
                DrawGroup::Painted { texture, blend } => {
                    let texture =
                        PackageAssets::mode_texture(&assets, texture, ImageSampler::Default);
                    let material = materials.add(FileBlend::particles(texture, *blend));
                    GroupMesh::new(material, GroupKind::Particles)
                }
                DrawGroup::Smudges => GroupMesh::smudges(smudges.add(SmudgeMaterial::default())),
            })
            .collect();
        // A track and a scorch draw as the ground they lie on, each of its own texture
        // (12-client.md, A scorch is a mark of the ground).
        let surface = load.terrain.as_ref().map(TerrainFile::surface);
        let mut mark = |path: &PackagePath| {
            let base = StandardMaterial {
                base_color_texture: Some(PackageAssets::mode_texture(
                    &assets,
                    path,
                    ImageSampler::Default,
                )),
                ..StandardMaterial::default()
            };
            let base = match surface {
                Some(surface) => StandardMaterial {
                    metallic: surface.metallic,
                    perceptual_roughness: surface.roughness,
                    reflectance: surface.specular * 0.5,
                    ..base
                },
                None => base,
            };
            GroupMesh::new(
                materials.add(FileBlend::marks(base, MARK_BIAS)),
                GroupKind::Marks,
            )
        };
        let track_meshes: Vec<GroupMesh> = plays.track_textures().iter().map(&mut mark).collect();
        if let Some(marks) = file.scorches() {
            commands.insert_resource(ScorchMesh::new(mark(&marks.texture)));
            commands.insert_resource(ScorchRun::new(marks.clone(), SEED));
        }
        // A stream adds its texture, repeated along it, as `W3DProjectileStreamDraw` draws with
        // `ShaderClass::_PresetAdditiveShader`.
        let repeated = ImageSampler::Descriptor(ImageSamplerDescriptor {
            address_mode_u: ImageAddressMode::Repeat,
            address_mode_v: ImageAddressMode::Repeat,
            ..ImageSamplerDescriptor::linear()
        });
        let mut additive = |texture: Handle<Image>| {
            let material = materials.add(FileBlend::particles(texture, Blend::Add));
            GroupMesh::new(material, GroupKind::Particles)
        };
        let texture = |path| PackageAssets::mode_texture(&assets, path, repeated.clone());
        let stream_meshes: Vec<GroupMesh> = (plays.stream_textures().iter())
            .map(|path| additive(texture(path)))
            .collect();
        // And a beam its texture, as `W3DLaserDraw` draws with the same shader, whose shape its
        // strips may tile by.
        let beam_textures: Vec<Handle<Image>> = plays.beam_textures().iter().map(texture).collect();
        let beam_meshes: Vec<GroupMesh> = beam_textures.iter().cloned().map(additive).collect();
        // A tracer is a streak of its color alone, blended by its alpha, as `Line3DClass` draws
        // with no texture.
        let tracers = materials.add(FileBlend::particles(Handle::default(), Blend::Alpha));
        commands.insert_resource(TracerMesh::new(GroupMesh::new(
            tracers,
            GroupKind::Particles,
        )));
        commands.insert_resource(TracerRun::new(SEED));
        // The pool of the pulses' lights, idle, so a pulse moves no entity between archetypes.
        let lights: Vec<Entity> = (0..file.pulses())
            .map(|_| {
                let parts = (
                    PointLight::default(),
                    Transform::default(),
                    Visibility::Hidden,
                );
                commands.spawn(parts).id()
            })
            .collect();
        commands.insert_resource(PulseRun::new(lights));
        commands.insert_resource(ViewShake::new(file.shakes(), SEED));
        commands.insert_resource(ParticleRun::new(SEED));
        commands.insert_resource(WreckRun::new(SEED));
        commands.insert_resource(FallRun::default());
        commands.insert_resource(TreadRun::new(file.treads()));
        commands.insert_resource(TrackRun::new(file.tracks(), track_meshes.len()));
        commands.insert_resource(ChassisRun::new(file.rides(), SEED));
        commands.insert_resource(EffectSteps::new(file.wrecks()));
        commands.insert_resource(ParticleMeshes::new(meshes));
        commands.insert_resource(TrackMeshes::new(track_meshes));
        commands.insert_resource(StreamRun::new(stream_meshes.len()));
        commands.insert_resource(StreamMeshes::new(stream_meshes));
        commands.insert_resource(BeamRun::new(beam_meshes.len()));
        commands.insert_resource(BeamMeshes::new(beam_meshes, beam_textures));
        commands.insert_resource(DrawingFollows::default());
        commands.insert_resource(StateRun::default());
        commands.insert_resource(DamageRun::new(SEED));
        commands.insert_resource(DeathsUnderWay::default());
        commands.insert_resource(plays);
        commands.insert_resource(book);
    }

    /// Draws each light of the pulses' pool as their run says, after a step changed it: a pulse's
    /// at its place, of its color, range and strength, an idle one hidden.
    fn light(
        pulses: Res<'_, PulseRun>,
        mut lights: Query<'_, '_, (&mut Transform, &mut PointLight, &mut Visibility)>,
    ) {
        if !pulses.is_changed() {
            return;
        }
        for PulseDraw { light, shown } in pulses.draws() {
            let (mut place, mut point, mut visibility) =
                lights.get_mut(light).expect("a pulse's light is spawned");
            let Some(PulseLight {
                at,
                color,
                intensity,
                range,
            }) = shown
            else {
                visibility.set_if_neq(Visibility::Hidden);
                continue;
            };
            if place.translation != at {
                place.translation = at;
            }
            if point.color != color || point.intensity != intensity || point.range != range {
                point.color = color;
                point.intensity = intensity;
                point.range = range;
            }
            visibility.set_if_neq(Visibility::Inherited);
        }
    }

    /// The ground's height under a point's `x` and `z`, of the map's heights, 0 on a map of
    /// none.
    fn ground(heights: Option<&GroundHeights>) -> impl Fn(f32, f32) -> f32 + '_ {
        move |x, z| heights.map_or(0.0, |heights| heights.at(x, z))
    }
}

impl WreckSpawns<'_, '_> {
    /// Spawns a wreck of the scene at `scene`, at `place`.
    fn spawn(&mut self, scene: &AssetPath<'static>, place: Transform) -> Entity {
        let scene = WorldAssetRoot(self.scenes.scene(scene, &self.assets));
        self.commands.spawn((scene, place, Paint::default())).id()
    }
}

#[cfg(test)]
mod tests;
