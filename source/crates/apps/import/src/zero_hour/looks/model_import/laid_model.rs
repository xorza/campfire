use std::collections::BTreeSet;

use campfire_client_files::WearerPaint;
use campfire_values::PackagePath;
use gltf_json::{Extras, Mesh, Node};

use crate::gltf::glb_builder::GlbBuilder;
use crate::gltf::mesh_geometry::{MeshGeometry, PrimitiveAttributes};
use crate::gltf::model_bounds::ModelBounds;
use crate::zero_hour::archive_path::ArchivePath;
use crate::zero_hour::error::ModelError;
use crate::zero_hour::format::w3d::w3d_mesh::VertexMaterial;
use crate::zero_hour::format::w3d::w3d_mesh::shader::{
    DestBlend, DetailColor, PrimaryGradient, Shader, SrcBlend,
};
use crate::zero_hour::install::art_paths::ArtPaths;
use crate::zero_hour::looks::model_import::model_builder::ModelBuilder;
use crate::zero_hour::looks::model_import::w3d_material::{
    self, MaterialKey, MaterialTexture, Source,
};

/// A model laid by the import, not read from a file, as a map's drawn bridges: its glTF, its
/// highest point, the files of the textures it draws with, and the names of those no archive
/// holds, which it draws as the game's `MissingTexture`.
#[derive(Debug)]
pub(crate) struct LaidModel {
    pub(crate) glb: GlbBuilder,
    pub(crate) top: Option<f32>,
    pub(crate) textures: BTreeSet<ArchivePath>,
    pub(crate) missing_textures: BTreeSet<String>,
}

/// The mesh of a laid model: its vertices and normals on glTF's axes from the model's origin,
/// each vertex's texture coordinates, and its parts.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LaidMesh {
    pub(crate) positions: Vec<[f32; 3]>,
    pub(crate) normals: Vec<[f32; 3]>,
    pub(crate) coordinates: Vec<[f32; 2]>,
    pub(crate) parts: Vec<LaidPart>,
}

/// The triangles of a laid mesh drawn with one texture, by its name, each three of the mesh's
/// vertices.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LaidPart {
    pub(crate) texture: String,
    pub(crate) triangles: Vec<[u32; 3]>,
}

/// The shader `W3DBridgeBuffer` draws every bridge with, `SC_ALPHA_DETAIL`: blended by its
/// texture's alpha, alpha tested, its texture times the light, writing its depth, and of both
/// sides, as it culls none.
const BRIDGE: Shader = Shader {
    depth_write: true,
    dest_blend: DestBlend::OneMinusSrcAlpha,
    primary_gradient: PrimaryGradient::Modulate,
    detail_color: DetailColor::Disable,
    src_blend: SrcBlend::SrcAlpha,
    alpha_test: true,
    texturing: true,
};

impl LaidModel {
    /// The model `name` of `mesh`, whose file goes to `path`: one node of one mesh at its
    /// origin, a primitive of each part, drawn as the original draws a bridge: its texture, found
    /// by `art`, times the light of a white material, as the terrain's lights light it
    /// (09-zero-hour.md, A drawn bridge is a map's deck and a map's model).
    pub(crate) fn of(
        name: &str,
        path: PackagePath,
        mesh: &LaidMesh,
        art: ArtPaths<'_>,
    ) -> Result<Self, ModelError> {
        let mut builder = ModelBuilder::new(name, path);
        let triangles: Vec<[u32; 3]> = (mesh.parts.iter())
            .flat_map(|part| part.triangles.iter().copied())
            .collect();
        let geometry = MeshGeometry::new(
            mesh.positions.clone(),
            mesh.normals.clone(),
            None,
            &triangles,
        );
        let mut primitives = Vec::with_capacity(mesh.parts.len());
        for part in &mesh.parts {
            let attributes = PrimitiveAttributes {
                coordinates: Some(&mesh.coordinates),
                colors: None,
            };
            let order = w3d_material::triangle_order(BRIDGE);
            let Some(drawn) = geometry.primitive(&part.triangles, attributes, order) else {
                continue;
            };
            let material_texture = if let Some(path) = art.texture(&part.texture) {
                builder.textures.insert(path.clone());
                MaterialTexture::Texture { path, flags: 0 }
            } else {
                builder.missing_textures.insert(part.texture.clone());
                MaterialTexture::Missing
            };
            let key = MaterialKey {
                material_texture,
                source: Source::Pass {
                    shader: BRIDGE,
                    material: VertexMaterial::WHITE,
                },
                two_sided: true,
                depth_bias: 0,
                wearer: WearerPaint::NONE,
            };
            let material = builder.material(key)?;
            primitives.push(ModelBuilder::primitive(
                drawn.write(&mut builder.glb),
                material,
            ));
        }
        if primitives.is_empty() {
            return Err(ModelError::Empty(name.to_owned()));
        }
        let mesh = builder.glb.mesh(Mesh {
            extensions: None,
            extras: Extras::default(),
            name: Some(name.to_owned()),
            primitives,
            weights: None,
        });
        let node = builder.glb.node(Node {
            name: Some(name.to_owned()),
            mesh: Some(mesh),
            ..Node::default()
        });
        builder.glb.scene().nodes.push(node);
        let top = ModelBounds::of(builder.glb.document()).top(&[]);
        Ok(Self {
            glb: builder.glb,
            top,
            textures: builder.textures,
            missing_textures: builder.missing_textures,
        })
    }
}
