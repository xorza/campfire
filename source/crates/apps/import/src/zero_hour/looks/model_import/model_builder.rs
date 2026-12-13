use std::collections::{BTreeMap, BTreeSet};

use bevy_math::Vec3;
use campfire_client_files::{Blend, TeamPaint};

use gltf_json::mesh::{Mode, Primitive};
use gltf_json::texture::Info;
use gltf_json::validation::Checked;
use gltf_json::{Extras, Index, Material, Mesh, Node, Skin};

use crate::gltf::glb_builder::GlbBuilder;
use crate::gltf::mesh_geometry::{
    MeshGeometry, PrimitiveAccessors, PrimitiveAttributes, TriangleOrder, VertexSkin,
};
use crate::pose::RigidPose;
use crate::zero_hour::archive_path::ArchivePath;
use crate::zero_hour::error::ModelError;
use crate::zero_hour::format::w3d::hierarchy::Hierarchy;
use crate::zero_hour::format::w3d::hlod::SubObject;
use crate::zero_hour::format::w3d::w3d_mesh::material_pass::{MaterialPass, Stage};
use crate::zero_hour::format::w3d::w3d_mesh::{VertexMaterial, W3dMesh};
use crate::zero_hour::install::game_path;
use crate::zero_hour::looks::axes;
use crate::zero_hour::looks::model_import::model_textures::ModelTextures;
use crate::zero_hour::looks::model_import::w3d_material::{
    self, KeyMaterial, MaterialKey, Source, Surface,
};
use crate::zero_hour::looks::model_nodes::{LookSubObject, ModelNodes, PivotName};
use crate::zero_hour::looks::pivot_nodes::PivotNodes;

/// A model as it is built: its glTF, its materials by their keys, and the textures no archive
/// holds.
#[derive(Debug)]
pub(super) struct ModelBuilder {
    name: String,
    pub(super) glb: GlbBuilder,
    keys: Vec<MaterialKey>,
    pub(super) missing_textures: BTreeSet<String>,
    /// The files of the textures its meshes draw with, which the import converts.
    pub(super) textures: BTreeSet<ArchivePath>,
}

/// The triangles of a pass that one primitive draws: those of one texture, none first, one
/// shader and one vertex material, none in a pass that names none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct PassGroup {
    texture: Option<u32>,
    shader: u32,
    material: Option<u32>,
}

/// The triangles of a detail stage that one texture and shader draw, and how they mix in.
#[derive(Debug)]
struct DetailGroup {
    blend: Blend,
    triangles: Vec<[u32; 3]>,
}

impl ModelBuilder {
    /// The builder of the model `name`, of nothing yet.
    pub(super) fn new(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            glb: GlbBuilder::new(),
            keys: Vec::new(),
            missing_textures: BTreeSet::new(),
            textures: BTreeSet::new(),
        }
    }

    /// An HLOD: each pivot a node in its parent's, and each sub-object a node of its mesh on its
    /// pivot's; a skin's at the scene's root, its vertices at their bind pose, each moved by its
    /// bone's node (09-zero-hour.md, A skin is a glTF skin).
    pub(super) fn hlod(
        &mut self,
        hierarchy: &Hierarchy,
        sub_objects: &[&SubObject],
        meshes: &[Option<&W3dMesh>],
        textures: &ModelTextures,
    ) -> Result<ModelNodes, ModelError> {
        if sub_objects
            .iter()
            .any(|sub| sub.pivot >= hierarchy.pivots.len())
        {
            return Err(ModelError::Pivot);
        }
        let poses = hierarchy.poses();
        let PivotNodes { nodes: pivots } = PivotNodes::of(hierarchy, &mut self.glb);
        let mut nodes = ModelNodes {
            sub_objects: Vec::new(),
            pivots: hierarchy
                .pivots
                .iter()
                .map(|pivot| PivotName {
                    name: pivot.name.clone(),
                    parent: pivot.parent,
                    pose: pivot.pose(),
                })
                .collect(),
        };
        let skin = meshes
            .iter()
            .any(|mesh| mesh.is_some_and(|mesh| mesh.bones.is_some()))
            .then(|| self.skin(&poses, &pivots));
        for (sub, mesh) in sub_objects.iter().zip(meshes) {
            let Some(mesh) = mesh else {
                nodes.sub_objects.push(LookSubObject {
                    name: sub.name.clone(),
                    pivot: sub.pivot,
                    drawn: false,
                    hidden: true,
                });
                continue;
            };
            let mesh_index = self.mesh(mesh, Some(&poses), textures)?;
            let node = self.glb.node(Node {
                name: Some(sub.name.clone()),
                mesh: Some(mesh_index),
                skin: skin.filter(|_| mesh.bones.is_some()),
                ..Node::default()
            });
            if mesh.bones.is_some() {
                self.glb.scene().nodes.push(node);
            } else {
                self.glb.child(pivots[sub.pivot], node);
            }
            nodes.sub_objects.push(LookSubObject {
                name: sub.name.clone(),
                pivot: sub.pivot,
                drawn: true,
                hidden: mesh.is_hidden(),
            });
        }
        // A default look hides nodes by name, so each names one node.
        let mut names = BTreeSet::new();
        if let Some(twice) = self
            .glb
            .document()
            .nodes
            .iter()
            .find(|node| !names.insert(&node.name))
        {
            return Err(ModelError::NodeName(
                twice.name.clone().expect("the builder names each node"),
            ));
        }
        Ok(nodes)
    }

    /// The skin of the nodes `pivots`, each a joint whose inverse bind matrix undoes its pose of
    /// `poses` on glTF's axes, so a vertex bound to it stays where it is placed until its node
    /// moves.
    fn skin(&mut self, poses: &[RigidPose], pivots: &[Index<Node>]) -> Index<Skin> {
        let matrices: Vec<[f32; 16]> = poses
            .iter()
            .map(|&pose| axes::y_up_pose(pose).inverse().matrix())
            .collect();
        let inverse_bind_matrices = Some(self.glb.matrices(&matrices));
        self.glb.skin(Skin {
            extensions: None,
            extras: Extras::default(),
            inverse_bind_matrices,
            joints: pivots.to_vec(),
            name: None,
            skeleton: None,
        })
    }

    /// A mesh alone: one node of it, at the scene's root.
    pub(super) fn mesh_alone(
        &mut self,
        mesh: &W3dMesh,
        textures: &ModelTextures,
    ) -> Result<ModelNodes, ModelError> {
        if mesh.bones.is_some() {
            return Err(ModelError::SkinAlone);
        }
        let mesh_index = self.mesh(mesh, None, textures)?;
        let node = self.glb.node(Node {
            name: Some(mesh.name.clone()),
            mesh: Some(mesh_index),
            ..Node::default()
        });
        self.glb.scene().nodes.push(node);
        Ok(ModelNodes {
            sub_objects: vec![LookSubObject {
                name: mesh.name.clone(),
                pivot: 0,
                drawn: true,
                hidden: mesh.is_hidden(),
            }],
            pivots: Vec::new(),
        })
    }

    /// A glTF mesh of `mesh`: its vertices on glTF's axes, a skin's placed by each one's bone of
    /// `poses` and bound to that bone alone, as W3D binds it; for each pass, one primitive for each
    /// texture, shader and vertex material its triangles draw, and for its detail stage one for
    /// each texture and shader that mixes it in, each a layer over what is drawn before it, each
    /// of the vertices its own triangles draw (09-zero-hour.md, A W3D material becomes the one
    /// material; 09-zero-hour.md, Each primitive holds the vertices its triangles draw).
    pub(super) fn mesh(
        &mut self,
        mesh: &W3dMesh,
        poses: Option<&[RigidPose]>,
        textures: &ModelTextures,
    ) -> Result<Index<Mesh>, ModelError> {
        let pose_of = |vertex: usize| -> Result<RigidPose, ModelError> {
            match (&mesh.bones, poses) {
                (Some(bones), Some(poses)) => poses
                    .get(usize::from(bones[vertex]))
                    .copied()
                    .ok_or(ModelError::Pivot),
                _ => Ok(RigidPose::IDENTITY),
            }
        };
        let mut positions = Vec::with_capacity(mesh.positions.len());
        let mut normals = Vec::with_capacity(mesh.normals.len());
        for (vertex, (position, normal)) in mesh.positions.iter().zip(&mesh.normals).enumerate() {
            let pose = pose_of(vertex)?;
            positions.push(axes::y_up(
                pose.place(Vec3::from_array(*position)).to_array(),
            ));
            normals.push(axes::y_up(
                pose.rotate(Vec3::from_array(*normal)).to_array(),
            ));
        }
        let skin = mesh.bones.as_ref().map(|bones| VertexSkin {
            joints: bones.iter().map(|&bone| [bone, 0, 0, 0]).collect(),
            weights: vec![[1.0, 0.0, 0.0, 0.0]; bones.len()],
        });
        let geometry = MeshGeometry::new(positions, normals, skin, &mesh.triangles);
        let mut primitives = Vec::new();
        // Each pass, and its detail stage, draws over what is drawn before it, one depth bias up.
        let mut depth_bias = 0;
        for pass in &mesh.passes {
            let stage = pass.stage.as_ref();
            let lit =
                (0..mesh.triangles.len()).any(|at| !mesh.shader(pass.shaders.get(at)).is_unlit());
            if pass.colors.is_some() && lit && !Self::colors_are_diffuse(mesh, pass) {
                return Err(ModelError::VertexColors);
            }
            let coordinates = stage.map(|stage| Self::coordinates(stage, mesh.positions.len()));
            let mut groups: BTreeMap<PassGroup, Vec<[u32; 3]>> = BTreeMap::new();
            for (at, triangle) in mesh.triangles.iter().enumerate() {
                let shader = pass.shaders.get(at);
                let material =
                    pass.material(usize::try_from(triangle[0]).expect("a u32 fits usize"));
                let texture = stage
                    .filter(|_| mesh.shader(shader).texturing)
                    .and_then(|stage| stage.texture(at));
                let group = PassGroup {
                    texture,
                    shader,
                    material,
                };
                groups.entry(group).or_default().push(*triangle);
            }
            for (group, triangles) in groups {
                let PassGroup {
                    texture,
                    shader,
                    material,
                } = group;
                let shader = *mesh.shader(shader);
                let attributes = PrimitiveAttributes {
                    coordinates: coordinates.as_deref(),
                    colors: pass.colors.as_deref().filter(|_| !shader.is_unlit()),
                };
                let order = w3d_material::triangle_order(shader);
                let Some(drawn) = geometry.primitive(&triangles, attributes, order) else {
                    continue;
                };
                let surface = self.surface(mesh, texture, textures);
                let key = MaterialKey {
                    team: Self::team_paint(mesh, true, texture, &surface),
                    surface,
                    source: Source::Pass {
                        shader,
                        material: *mesh.material(material),
                    },
                    two_sided: mesh.is_two_sided(),
                    depth_bias,
                };
                let material = self.material(key)?;
                primitives.push(Self::primitive(drawn.write(&mut self.glb), material));
            }
            depth_bias += 1;
            let Some(detail) = &pass.detail else {
                continue;
            };
            let mut groups: BTreeMap<(Option<u32>, u32), DetailGroup> = BTreeMap::new();
            for (at, triangle) in mesh.triangles.iter().enumerate() {
                let shader = pass.shaders.get(at);
                let blend = w3d_material::detail_blend(*mesh.shader(shader))
                    .map_err(ModelError::DetailFunction)?;
                if let Some(blend) = blend {
                    groups
                        .entry((detail.texture(at), shader))
                        .or_insert_with(|| DetailGroup {
                            blend,
                            triangles: Vec::new(),
                        })
                        .triangles
                        .push(*triangle);
                }
            }
            if groups.is_empty() {
                continue;
            }
            let coordinates = Self::coordinates(detail, mesh.positions.len());
            for ((texture, _), DetailGroup { blend, triangles }) in groups {
                let attributes = PrimitiveAttributes {
                    coordinates: Some(&coordinates),
                    colors: None,
                };
                // A detail stage blends over its pass, so its triangles' order shows.
                let order = TriangleOrder::Given;
                let Some(drawn) = geometry.primitive(&triangles, attributes, order) else {
                    continue;
                };
                let surface = self.surface(mesh, texture, textures);
                let key = MaterialKey {
                    team: Self::team_paint(mesh, false, texture, &surface),
                    surface,
                    source: Source::Detail { blend },
                    two_sided: mesh.is_two_sided(),
                    depth_bias,
                };
                let material = self.material(key)?;
                primitives.push(Self::primitive(drawn.write(&mut self.glb), material));
            }
            depth_bias += 1;
        }
        // A glTF mesh needs a primitive; none of the shipped meshes a model draws lacks one.
        if primitives.is_empty() {
            return Err(ModelError::Empty(mesh.name.clone()));
        }
        Ok(self.glb.mesh(Mesh {
            extensions: None,
            extras: Extras::default(),
            name: Some(mesh.name.clone()),
            primitives,
            weights: None,
        }))
    }

    /// A primitive of triangles of `accessors`, drawn in their indices' order with `material`.
    fn primitive(accessors: PrimitiveAccessors, material: Index<Material>) -> Primitive {
        Primitive {
            attributes: accessors.attributes,
            extensions: None,
            extras: Extras::default(),
            indices: Some(accessors.indices),
            material: Some(material),
            mode: Checked::Valid(Mode::Triangles),
            targets: None,
        }
    }

    /// Whether the game's vertex colors are its diffuse color, as `MeshMatDescClass` makes them
    /// when its vertex materials use diffuse light, and ambient or not, but no emissive light:
    /// the colors times the diffuse color and opacity, which glTF's colors times its base color
    /// are. With emissive light, the game moves them to another channel. A mesh whose shaders
    /// draw their textures alone uses no vertex colors, so it needs none of this.
    pub(super) fn colors_are_diffuse(mesh: &W3dMesh, pass: &MaterialPass) -> bool {
        let used = |vertex: usize| mesh.material(pass.material(vertex));
        let materials: Vec<&VertexMaterial> = (0..mesh.positions.len()).map(used).collect();
        let lit = |color: fn(&VertexMaterial) -> [u8; 3]| {
            materials.iter().any(|material| color(material) != [0; 3])
        };
        lit(|material| material.diffuse) && !lit(|material| material.emissive)
    }

    /// The coordinates of `stage` over `vertices` vertices. The game reads `V` as `1 − V`, D3D's
    /// texture origin at the top, which is glTF's too. A stage with no coordinates samples `0, 0`
    /// at every vertex, D3D's and glTF's alike.
    fn coordinates(stage: &Stage, vertices: usize) -> Vec<[f32; 2]> {
        if stage.coordinates.is_empty() {
            vec![[0.0; 2]; vertices]
        } else {
            stage
                .coordinates
                .iter()
                .map(|&[u, v]| [u, 1.0 - v])
                .collect()
        }
    }

    /// How a team colors a material of `mesh`, of a pass's vertex materials if `pass`, of the
    /// texture `id` that draws as `surface`: a texture no archive holds draws as the game's
    /// `MissingTexture`, which no team recolors.
    fn team_paint(mesh: &W3dMesh, pass: bool, id: Option<u32>, surface: &Surface) -> TeamPaint {
        let texture = id
            .filter(|_| matches!(surface, Surface::Texture { .. }))
            .map(|id| {
                mesh.textures[usize::try_from(id).expect("a u32 fits usize")]
                    .name
                    .as_str()
            });
        w3d_material::team_paint(&mesh.name, pass, texture)
    }

    /// What a triangle of the texture `id` of `mesh` is drawn with: nothing for none, the
    /// archives' file of its name, or `MissingTexture` for a name no archive holds, which the
    /// report names.
    fn surface(&mut self, mesh: &W3dMesh, id: Option<u32>, textures: &ModelTextures) -> Surface {
        let Some(id) = id else {
            return Surface::Untextured;
        };
        let texture = &mesh.textures[usize::try_from(id).expect("a u32 fits usize")];
        if let Some(path) = textures.get(&texture.name) {
            self.textures.insert(path.clone());
            Surface::Texture {
                path: path.clone(),
                flags: texture.flags,
            }
        } else {
            self.missing_textures.insert(texture.name.clone());
            Surface::Missing
        }
    }

    /// The glTF material of `key`, the model's `<name>_<index>`, made at its first use.
    fn material(&mut self, key: MaterialKey) -> Result<Index<Material>, ModelError> {
        if let Some(at) = self.keys.iter().position(|known| *known == key) {
            return Ok(Index::new(
                u32::try_from(at).expect("a model's materials fit u32"),
            ));
        }
        let name = format!("{}_{}", self.name, self.keys.len());
        let model = game_path::model(&self.name)?;
        let KeyMaterial { mut gltf, texture } = key.convert(&name, &model)?;
        gltf.pbr_metallic_roughness.base_color_texture = texture.map(|texture| Info {
            index: self
                .glb
                .texture(texture.uri, texture.wrap_s, texture.wrap_t),
            tex_coord: 0,
            extensions: None,
            extras: Extras::default(),
        });
        let at = self.glb.material(gltf);
        self.keys.push(key);
        debug_assert_eq!(
            at.value(),
            self.keys.len() - 1,
            "a key is its material's index"
        );
        Ok(at)
    }
}
