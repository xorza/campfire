use bevy::asset::{Assets, Handle, RenderAssetUsages};
use bevy::camera::Camera3d;
use bevy::camera::primitives::Aabb;
use bevy::camera::visibility::{NoAutoAabb, NoFrustumCulling, Visibility};
use bevy::ecs::change_detection::DetectChanges;
use bevy::ecs::entity::Entity;
use bevy::ecs::query::{With, Without};
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Commands, Query, Res, ResMut, Single};
use bevy::image::Image;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::math::Vec3;
use bevy::mesh::{Indices, Mesh, Mesh3d, PrimitiveTopology, VertexAttributeValues};
use bevy::pbr::MeshMaterial3d;
use bevy::picking::Pickable;
use bevy::time::Time;
use bevy::transform::components::{GlobalTransform, Transform};

use crate::view::effects::EffectsPlugin;
use crate::view::effects::beam_run::{BeamRun, BeamView};
use crate::view::effects::effect_book::{EffectBook, GroupId};
use crate::view::effects::effect_plays::EffectPlays;
use crate::view::effects::effect_steps::EffectSteps;
use crate::view::effects::particle_quads::{GroupQuads, ParticleQuads, ParticleView, ViewAxes};
use crate::view::effects::particle_run::ParticleRun;
use crate::view::effects::scorch_run::ScorchRun;
use crate::view::effects::smudge_material::SmudgeMaterial;
use crate::view::effects::stream_run::{StreamRun, StreamView};
use crate::view::effects::tracer_run::{TracerRun, TracerView};
use crate::view::effects::track_run::TrackRun;
use crate::view::file_material::FileMaterial;
use crate::view::ground_heights::GroundHeights;
use crate::view::view_clock::ViewClock;

/// The particles' draw groups, by the book's groups: the frame's quads, and each group's mesh.
#[derive(Resource, Debug)]
pub(super) struct ParticleMeshes {
    quads: ParticleQuads,
    groups: Vec<GroupMesh>,
}

/// The tracks' draw groups, by their textures' places: each group's mesh.
#[derive(Resource, Debug)]
pub(super) struct TrackMeshes(Vec<GroupMesh>);

/// The scorches' draw group, of the marks' texture.
#[derive(Resource, Debug)]
pub(super) struct ScorchMesh(GroupMesh);

/// The tracers' draw group, of their colors alone.
#[derive(Resource, Debug)]
pub(super) struct TracerMesh(GroupMesh);

/// The streams' draw groups, by their textures' places: each group's mesh.
#[derive(Resource, Debug)]
pub(super) struct StreamMeshes(Vec<GroupMesh>);

/// The beams' draw groups, by their textures' places: each group's mesh, its texture, and the
/// frame's width over height of each texture, which a strip that tiles by its width reads.
#[derive(Resource, Debug)]
pub(super) struct BeamMeshes {
    groups: Vec<GroupMesh>,
    textures: Vec<Handle<Image>>,
    aspects: Vec<f32>,
}

/// A draw group: its material, what it draws, by its place among the groups, and its mesh.
#[derive(Debug)]
pub(crate) struct GroupMesh {
    material: GroupMaterial,
    kind: GroupKind,
    drawn: GroupDrawn,
}

/// What a group draws with: a file material, or the smudges' material, whose mesh carries each
/// vertex's jitter as its second texture coordinates (02-engine-core.md, A smudge bends what lies
/// behind it).
#[derive(Debug)]
enum GroupMaterial {
    File(Handle<FileMaterial>),
    Smudges(Handle<SmudgeMaterial>),
}

/// What a group draws: particles, which no shadow falls on, and which the blended meshes are
/// ordered among by where they are, or a ground's marks, which take the shadows the ground takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GroupKind {
    Particles,
    Marks,
}

/// A group's mesh and its entity: not made until the group first holds a quad, as Bevy's mesh
/// allocator takes no mesh of no vertex, then shown while it holds any and hidden while it holds
/// none.
#[derive(Debug)]
enum GroupDrawn {
    Unmade,
    Shown(DrawnGroup),
    Hidden(DrawnGroup),
}

/// A draw group's mesh and its entity.
#[derive(Debug)]
struct DrawnGroup {
    mesh: Handle<Mesh>,
    entity: Entity,
}

impl ParticleMeshes {
    pub(super) fn new(groups: Vec<GroupMesh>) -> Self {
        Self {
            quads: ParticleQuads::default(),
            groups,
        }
    }
}

impl TrackMeshes {
    pub(super) const fn new(groups: Vec<GroupMesh>) -> Self {
        Self(groups)
    }
}

impl ScorchMesh {
    pub(super) const fn new(group: GroupMesh) -> Self {
        Self(group)
    }
}

impl TracerMesh {
    pub(super) const fn new(group: GroupMesh) -> Self {
        Self(group)
    }
}

impl StreamMeshes {
    pub(super) const fn new(groups: Vec<GroupMesh>) -> Self {
        Self(groups)
    }
}

impl BeamMeshes {
    /// The groups `groups`, of the textures `textures`, one each.
    pub(super) fn new(groups: Vec<GroupMesh>, textures: Vec<Handle<Image>>) -> Self {
        assert_eq!(
            groups.len(),
            textures.len(),
            "each beam group has its texture"
        );
        Self {
            aspects: vec![1.0; groups.len()],
            groups,
            textures,
        }
    }
}

impl EffectsPlugin {
    /// Writes each draw group's mesh of its particles' quads, facing the camera, each particle
    /// between its last two steps, of its tracks' marks and of its streams' strips, and shows the
    /// meshes that hold any.
    pub(super) fn draw(
        (book, run, steps, time): (
            Res<'_, EffectBook>,
            Res<'_, ParticleRun>,
            Res<'_, EffectSteps>,
            Res<'_, Time<ViewClock>>,
        ),
        (mut particles, mut tracks, mut track_meshes): (
            ResMut<'_, ParticleMeshes>,
            ResMut<'_, TrackRun>,
            ResMut<'_, TrackMeshes>,
        ),
        (mut streams, mut stream_meshes): (ResMut<'_, StreamRun>, ResMut<'_, StreamMeshes>),
        camera: Single<'_, '_, &Transform, With<Camera3d>>,
        roots: Query<'_, '_, &Transform, Without<Camera3d>>,
        mut meshes: ResMut<'_, Assets<Mesh>>,
        mut commands: Commands<'_, '_>,
    ) {
        let view = ParticleView {
            axes: ViewAxes {
                right: camera.right().into(),
                up: camera.up().into(),
            },
            eye: camera.translation,
            fraction: steps.fraction(book.step()),
        };
        let ParticleMeshes { quads, groups } = &mut *particles;
        quads.build(&book, &run, view);
        for (at, group) in groups.iter_mut().enumerate() {
            group.show(quads.group_mut(GroupId::of(at)), &mut meshes, &mut commands);
        }
        tracks.build();
        for (at, group) in track_meshes.0.iter_mut().enumerate() {
            group.show(tracks.group_mut(at), &mut meshes, &mut commands);
        }
        let view = StreamView {
            eye: camera.translation,
            seconds: time.elapsed_secs_f64(),
        };
        streams.build(view, |root| {
            roots.get(root).ok().map(|place| place.translation)
        });
        for (at, group) in stream_meshes.0.iter_mut().enumerate() {
            group.show(streams.group_mut(at), &mut meshes, &mut commands);
        }
    }

    /// Writes the tracers' mesh of their strips, facing the camera, each between its last two
    /// steps, and shows it while it holds any.
    pub(super) fn draw_tracers(
        (book, steps): (Res<'_, EffectBook>, Res<'_, EffectSteps>),
        (mut tracers, mut mesh): (ResMut<'_, TracerRun>, ResMut<'_, TracerMesh>),
        camera: Single<'_, '_, &Transform, With<Camera3d>>,
        mut meshes: ResMut<'_, Assets<Mesh>>,
        mut commands: Commands<'_, '_>,
    ) {
        tracers.build(TracerView {
            eye: camera.translation,
            fraction: steps.fraction(book.step()),
        });
        mesh.0.show(tracers.quads_mut(), &mut meshes, &mut commands);
    }

    /// Writes the scorches' mesh, after a scorch marked the ground or the ground moved under
    /// them, and shows it while it holds any.
    pub(super) fn draw_scorches(
        (mut scorches, mut mesh): (ResMut<'_, ScorchRun>, ResMut<'_, ScorchMesh>),
        heights: Option<Res<'_, GroundHeights>>,
        mut meshes: ResMut<'_, Assets<Mesh>>,
        mut commands: Commands<'_, '_>,
    ) {
        let moved = heights.as_ref().is_some_and(DetectChanges::is_changed);
        if !scorches.is_changed() && !moved {
            return;
        }
        scorches.build(heights.as_deref());
        mesh.0
            .show(scorches.quads_mut(), &mut meshes, &mut commands);
    }

    /// Writes each beams' draw group's mesh of its beams' strips, facing the camera, and shows
    /// the meshes that hold any. A beam starts at a barrel, a node within its drawing, so it
    /// reads where the last frame placed each in the world.
    pub(super) fn draw_beams(
        (plays, time): (Res<'_, EffectPlays>, Res<'_, Time<ViewClock>>),
        (mut beams, mut beam_meshes): (ResMut<'_, BeamRun>, ResMut<'_, BeamMeshes>),
        camera: Single<'_, '_, &Transform, With<Camera3d>>,
        nodes: Query<'_, '_, &GlobalTransform>,
        (mut meshes, images): (ResMut<'_, Assets<Mesh>>, Res<'_, Assets<Image>>),
        mut commands: Commands<'_, '_>,
    ) {
        let BeamMeshes {
            groups,
            textures,
            aspects,
        } = &mut *beam_meshes;
        for (aspect, texture) in aspects.iter_mut().zip(&*textures) {
            if let Some(image) = images.get(texture) {
                *aspect = image.aspect_ratio().ratio();
            }
        }
        let view = BeamView {
            eye: camera.translation,
            now: time.elapsed(),
            aspects,
        };
        beams.build(plays.beams(), view, |node| {
            nodes.get(node).ok().map(GlobalTransform::translation)
        });
        for (at, group) in groups.iter_mut().enumerate() {
            group.show(beams.group_mut(at), &mut meshes, &mut commands);
        }
    }
}

impl GroupMesh {
    /// A group of `kind` drawn with `material`, of no mesh until it first holds a quad.
    pub(crate) const fn new(material: Handle<FileMaterial>, kind: GroupKind) -> Self {
        Self {
            material: GroupMaterial::File(material),
            kind,
            drawn: GroupDrawn::Unmade,
        }
    }

    /// The group of the smudges, drawn with `material`, which particles draw in, of no mesh
    /// until it first holds a quad.
    pub(crate) const fn smudges(material: Handle<SmudgeMaterial>) -> Self {
        Self {
            material: GroupMaterial::Smudges(material),
            kind: GroupKind::Particles,
            drawn: GroupDrawn::Unmade,
        }
    }

    /// Draws `quads`: its mesh takes their buffers and gives the last frame's for them, which
    /// the next frame fills again, so no frame copies a group; made with its entity as it first
    /// holds a quad, hidden while it holds none.
    pub(crate) fn show(
        &mut self,
        quads: &mut GroupQuads,
        meshes: &mut Assets<Mesh>,
        commands: &mut Commands<'_, '_>,
    ) {
        let holds = !quads.indices.is_empty();
        let drawn = std::mem::replace(&mut self.drawn, GroupDrawn::Unmade);
        self.drawn = match (drawn, holds) {
            (GroupDrawn::Unmade, false) => GroupDrawn::Unmade,
            (GroupDrawn::Unmade, true) => GroupDrawn::Shown(self.make(quads, meshes, commands)),
            (GroupDrawn::Hidden(drawn), false) => GroupDrawn::Hidden(drawn),
            (GroupDrawn::Shown(drawn), false) => {
                commands.entity(drawn.entity).insert(Visibility::Hidden);
                GroupDrawn::Hidden(drawn)
            }
            (GroupDrawn::Hidden(drawn), true) => {
                commands.entity(drawn.entity).insert(Visibility::Inherited);
                self.write(&drawn, quads, meshes, commands);
                GroupDrawn::Shown(drawn)
            }
            (GroupDrawn::Shown(drawn), true) => {
                self.write(&drawn, quads, meshes, commands);
                GroupDrawn::Shown(drawn)
            }
        };
    }

    /// The box about `quads`' vertices, which Bevy orders a blended mesh among the others by the
    /// middle of and culls it by; `quads` hold a vertex.
    fn bounds(quads: &GroupQuads) -> Aabb {
        let points = quads.positions.iter().map(|&point| Vec3::from(point));
        Aabb::enclosing(points).expect("a group that draws holds a vertex")
    }

    /// Makes its mesh of `quads`, whose buffers it takes, and its entity. Particles hold the box
    /// about them, written each frame, so the transparent phase orders their group by where
    /// they are (02-engine-core.md, The ground's overlays draw first of the blended meshes);
    /// marks lie over the whole ground and are never culled.
    fn make(
        &self,
        quads: &mut GroupQuads,
        meshes: &mut Assets<Mesh>,
        commands: &mut Commands<'_, '_>,
    ) -> DrawnGroup {
        let bounds = Self::bounds(quads);
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(
            Mesh::ATTRIBUTE_POSITION,
            std::mem::take(&mut quads.positions),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, std::mem::take(&mut quads.uvs))
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, std::mem::take(&mut quads.colors))
        .with_inserted_indices(Indices::U32(std::mem::take(&mut quads.indices)));
        if let GroupMaterial::Smudges(_) = self.material {
            mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, std::mem::take(&mut quads.jitters));
        }
        let mesh = meshes.add(mesh);
        let mut entity = commands.spawn((
            Mesh3d(mesh.clone()),
            Transform::IDENTITY,
            Visibility::Inherited,
            NotShadowCaster,
            Pickable::IGNORE,
        ));
        match &self.material {
            GroupMaterial::File(material) => entity.insert(MeshMaterial3d(material.clone())),
            GroupMaterial::Smudges(material) => entity.insert(MeshMaterial3d(material.clone())),
        };
        match self.kind {
            GroupKind::Particles => entity.insert((NotShadowReceiver, bounds, NoAutoAabb)),
            GroupKind::Marks => entity.insert(NoFrustumCulling),
        };
        DrawnGroup {
            mesh,
            entity: entity.id(),
        }
    }

    /// Writes the mesh of `drawn` of `quads` by exchanging their buffers, and the box about a
    /// group of particles.
    fn write(
        &self,
        drawn: &DrawnGroup,
        quads: &mut GroupQuads,
        meshes: &mut Assets<Mesh>,
        commands: &mut Commands<'_, '_>,
    ) {
        if self.kind == GroupKind::Particles {
            commands.entity(drawn.entity).insert(Self::bounds(quads));
        }
        let Some(mut mesh) = meshes.get_mut(&drawn.mesh) else {
            return;
        };
        if let Some(VertexAttributeValues::Float32x3(positions)) =
            mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION)
        {
            std::mem::swap(positions, &mut quads.positions);
        }
        if let Some(VertexAttributeValues::Float32x2(uvs)) =
            mesh.attribute_mut(Mesh::ATTRIBUTE_UV_0)
        {
            std::mem::swap(uvs, &mut quads.uvs);
        }
        if let Some(VertexAttributeValues::Float32x4(colors)) =
            mesh.attribute_mut(Mesh::ATTRIBUTE_COLOR)
        {
            std::mem::swap(colors, &mut quads.colors);
        }
        if let Some(VertexAttributeValues::Float32x2(jitters)) =
            mesh.attribute_mut(Mesh::ATTRIBUTE_UV_1)
        {
            std::mem::swap(jitters, &mut quads.jitters);
        }
        if let Some(Indices::U32(indices)) = mesh.indices_mut() {
            std::mem::swap(indices, &mut quads.indices);
        }
    }
}

#[cfg(test)]
mod tests;
