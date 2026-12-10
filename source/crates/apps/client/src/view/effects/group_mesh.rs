use bevy::asset::{Assets, Handle, RenderAssetUsages};
use bevy::camera::Camera3d;
use bevy::camera::visibility::{NoFrustumCulling, Visibility};
use bevy::ecs::entity::Entity;
use bevy::ecs::query::With;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Commands, Res, ResMut, Single};
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, Mesh, Mesh3d, PrimitiveTopology, VertexAttributeValues};
use bevy::pbr::MeshMaterial3d;
use bevy::picking::Pickable;
use bevy::transform::components::Transform;

use crate::view::effects::EffectsPlugin;
use crate::view::effects::effect_book::{EffectBook, GroupId};
use crate::view::effects::particle_quads::{GroupQuads, ParticleQuads, ViewAxes};
use crate::view::effects::particle_run::ParticleRun;
use crate::view::effects::track_run::TrackRun;
use crate::view::file_material::FileMaterial;

/// The particles' draw groups, by the book's groups: the frame's quads, and each group's mesh.
#[derive(Resource, Debug)]
pub(super) struct ParticleMeshes {
    quads: ParticleQuads,
    groups: Vec<GroupMesh>,
}

/// The tracks' draw groups, by their textures' places: each group's mesh.
#[derive(Resource, Debug)]
pub(super) struct TrackMeshes(Vec<GroupMesh>);

/// A draw group's material, its mesh and the mesh's entity, made as the group first holds a quad,
/// as Bevy's mesh allocator takes no mesh of no vertex, whether the entity shows, and what it
/// draws, by its place among the groups.
#[derive(Debug)]
pub(super) struct GroupMesh {
    material: Handle<FileMaterial>,
    drawn: Option<DrawnGroup>,
    shown: bool,
    kind: GroupKind,
}

/// What a group draws: particles, which no shadow falls on, or a ground's marks, which take the
/// shadows the ground takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum GroupKind {
    Particles,
    Marks,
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

impl EffectsPlugin {
    /// Writes each draw group's mesh of its particles' quads, facing the camera, and of its
    /// tracks' marks, and shows the meshes that hold any.
    pub(super) fn draw(
        (book, run): (Res<'_, EffectBook>, Res<'_, ParticleRun>),
        (mut particles, mut tracks, mut track_meshes): (
            ResMut<'_, ParticleMeshes>,
            ResMut<'_, TrackRun>,
            ResMut<'_, TrackMeshes>,
        ),
        camera: Single<'_, '_, &Transform, With<Camera3d>>,
        mut meshes: ResMut<'_, Assets<Mesh>>,
        mut commands: Commands<'_, '_>,
    ) {
        let view = ViewAxes {
            right: camera.right().into(),
            up: camera.up().into(),
        };
        let ParticleMeshes { quads, groups } = &mut *particles;
        quads.build(&book, &run, view);
        for (at, group) in groups.iter_mut().enumerate() {
            group.show(quads.group(GroupId::of(at)), &mut meshes, &mut commands);
        }
        tracks.build();
        for (at, group) in track_meshes.0.iter_mut().enumerate() {
            group.show(tracks.group(at), &mut meshes, &mut commands);
        }
    }
}

impl GroupMesh {
    /// A group of `kind` drawn with `material`, of no mesh until it first holds a quad.
    pub(super) const fn new(material: Handle<FileMaterial>, kind: GroupKind) -> Self {
        Self {
            material,
            drawn: None,
            shown: false,
            kind,
        }
    }

    /// Writes its mesh of `quads` in place, made with its entity as it first holds a quad, and
    /// shows the entity while it holds any.
    fn show(
        &mut self,
        quads: &GroupQuads,
        meshes: &mut Assets<Mesh>,
        commands: &mut Commands<'_, '_>,
    ) {
        let shown = !quads.indices.is_empty();
        let Some(drawn) = &self.drawn else {
            if shown {
                let mesh = meshes.add(Self::mesh_of(quads));
                let mut entity = commands.spawn((
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(self.material.clone()),
                    Transform::IDENTITY,
                    NoFrustumCulling,
                    NotShadowCaster,
                    Pickable::IGNORE,
                ));
                if self.kind == GroupKind::Particles {
                    entity.insert(NotShadowReceiver);
                }
                let entity = entity.id();
                self.drawn = Some(DrawnGroup { mesh, entity });
                self.shown = true;
            }
            return;
        };
        if shown != self.shown {
            self.shown = shown;
            let visibility = if shown {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
            commands.entity(drawn.entity).insert(visibility);
        }
        if !shown {
            return;
        }
        let Some(mut mesh) = meshes.get_mut(&drawn.mesh) else {
            return;
        };
        if let Some(VertexAttributeValues::Float32x3(positions)) =
            mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION)
        {
            positions.clear();
            positions.extend_from_slice(&quads.positions);
        }
        if let Some(VertexAttributeValues::Float32x2(uvs)) =
            mesh.attribute_mut(Mesh::ATTRIBUTE_UV_0)
        {
            uvs.clear();
            uvs.extend_from_slice(&quads.uvs);
        }
        if let Some(VertexAttributeValues::Float32x4(colors)) =
            mesh.attribute_mut(Mesh::ATTRIBUTE_COLOR)
        {
            colors.clear();
            colors.extend_from_slice(&quads.colors);
        }
        if let Some(Indices::U32(indices)) = mesh.indices_mut() {
            indices.clear();
            indices.extend_from_slice(&quads.indices);
        }
    }

    /// The mesh of `quads`, a group's first.
    fn mesh_of(quads: &GroupQuads) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, quads.positions.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, quads.uvs.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, quads.colors.clone())
        .with_inserted_indices(Indices::U32(quads.indices.clone()))
    }
}
