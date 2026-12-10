use crate::zero_hour::format::w3d::error::{W3dError, W3dList, W3dPart};
use crate::zero_hour::format::w3d::w3d_chunks::W3dChunks;
use crate::zero_hour::format::w3d::w3d_fields::W3dFields;
use crate::zero_hour::format::w3d::w3d_mesh::material_pass::{Indexing, MaterialPass, Stage};
use crate::zero_hour::format::w3d::w3d_mesh::shader::Shader;

pub(crate) mod material_pass;
pub(crate) mod shader;

/// A W3D mesh, what a model draws of it: its full name, its flags, its vertices, its triangles,
/// and its material passes, one at least, as `MeshModelClass` reads them. Every float but a texture
/// coordinate is finite: 35 shipped meshes hold `NaN` ones.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct W3dMesh {
    /// `container.mesh`, or `mesh` alone if the container's name is empty.
    pub(crate) name: String,
    pub(crate) flags: u32,
    pub(crate) positions: Vec<[f32; 3]>,
    pub(crate) normals: Vec<[f32; 3]>,
    /// For a skin, each vertex's bone.
    pub(crate) bones: Option<Vec<u16>>,
    /// Each triangle's vertices, counter-clockwise from its front.
    pub(crate) triangles: Vec<[u32; 3]>,
    pub(crate) shaders: Vec<Shader>,
    pub(crate) materials: Vec<VertexMaterial>,
    pub(crate) textures: Vec<Texture>,
    pub(crate) passes: Vec<MaterialPass>,
}

/// A vertex material's colors: ambient, diffuse and emissive, each red, green and blue, and its
/// opacity.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct VertexMaterial {
    pub(crate) ambient: [u8; 3],
    pub(crate) diffuse: [u8; 3],
    pub(crate) emissive: [u8; 3],
    pub(crate) opacity: f32,
}

impl VertexMaterial {
    /// The vertex material of a pass that names none: the game gives such a pass a new one, of
    /// white ambient and diffuse, no emissive, and opaque (`MeshMatDescClass::Post_Load_Process`;
    /// 09-zero-hour.md, A pass that names no vertex material is white).
    pub(crate) const WHITE: Self = Self {
        ambient: [255; 3],
        diffuse: [255; 3],
        emissive: [0; 3],
        opacity: 1.0,
    };
}

/// A texture a mesh names, and its flags.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Texture {
    pub(crate) name: String,
    pub(crate) flags: u16,
}

/// The flags a mesh's header holds.
pub(crate) const HIDDEN: u32 = 0x1000;
pub(crate) const TWO_SIDED: u32 = 0x2000;
const GEOMETRY: u32 = 0x00FF_0000;
const SKIN: u32 = 0x0002_0000;

const HEADER: u32 = 0x1F;
const VERTICES: u32 = 0x02;
const NORMALS: u32 = 0x03;
const INFLUENCES: u32 = 0x0E;
const TRIANGLES: u32 = 0x20;
const SHADERS: u32 = 0x29;
const VERTEX_MATERIALS: u32 = 0x2A;
const VERTEX_MATERIAL: u32 = 0x2B;
const VERTEX_MATERIAL_INFO: u32 = 0x2D;
const TEXTURES: u32 = 0x30;
const TEXTURE: u32 = 0x31;
const TEXTURE_NAME: u32 = 0x32;
const TEXTURE_INFO: u32 = 0x33;
const MATERIAL_PASS: u32 = 0x38;

/// A name's bytes, `W3D_NAME_LEN`.
const NAME: usize = 16;

impl W3dMesh {
    pub(crate) fn read(body: &[u8]) -> Result<Self, W3dError> {
        let mut header = None;
        let mut positions = Vec::new();
        let mut normals = Vec::new();
        let mut bones = None;
        let mut triangles = Vec::new();
        let mut shaders = Vec::new();
        let mut materials = Vec::new();
        let mut textures = Vec::new();
        let mut passes = Vec::new();
        for chunk in W3dChunks::of(body) {
            let chunk = chunk?;
            let mut fields = W3dFields::of(chunk.body);
            match chunk.id {
                HEADER => {
                    fields.cursor.u32()?;
                    let flags = fields.cursor.u32()?;
                    let name = fields.name(NAME)?;
                    let container = fields.name(NAME)?;
                    let triangles = fields.cursor.u32()?;
                    let vertices = fields.cursor.u32()?;
                    header = Some((flags, name, container, triangles, vertices));
                }
                VERTICES => positions = Self::vectors(&mut fields)?,
                NORMALS => normals = Self::vectors(&mut fields)?,
                INFLUENCES => {
                    let records = fields.records::<8>()?.iter();
                    let bone = |record: &[u8; 8]| u16::from_le_bytes([record[0], record[1]]);
                    bones = Some(records.map(bone).collect());
                }
                TRIANGLES => triangles = Self::triangles(&mut fields)?,
                SHADERS => {
                    shaders = (fields.records::<16>()?.iter()).map(Shader::read).collect();
                }
                VERTEX_MATERIALS => {
                    for material in W3dChunks::of(chunk.body) {
                        let material = material?;
                        if material.id != VERTEX_MATERIAL {
                            continue;
                        }
                        let info = W3dChunks::of(material.body)
                            .first_of(VERTEX_MATERIAL_INFO, W3dPart::VertexMaterialInfo)?;
                        materials.push(Self::vertex_material(info.body)?);
                    }
                }
                TEXTURES => {
                    for texture in W3dChunks::of(chunk.body) {
                        let texture = texture?;
                        if texture.id == TEXTURE {
                            textures.push(Self::texture(texture.body)?);
                        }
                    }
                }
                MATERIAL_PASS => passes.push(MaterialPass::read(chunk.body)?),
                _ => {}
            }
        }
        let (flags, name, container, triangle_count, vertex_count) =
            header.ok_or(W3dError::Missing(W3dPart::MeshHeader))?;
        let mesh = Self {
            name: if container.is_empty() {
                name
            } else {
                format!("{container}.{name}")
            },
            flags,
            positions,
            normals,
            bones,
            triangles,
            shaders,
            materials,
            textures,
            passes,
        };
        // A mesh of no pass is drawn by no material; none ships.
        if mesh.passes.is_empty() {
            return Err(W3dError::Missing(W3dPart::MaterialPass));
        }
        mesh.check(triangle_count, vertex_count)?;
        Ok(mesh)
    }

    /// Whether the game draws it hidden until a state shows it.
    pub(crate) const fn is_hidden(&self) -> bool {
        self.flags & HIDDEN != 0
    }

    pub(crate) const fn is_two_sided(&self) -> bool {
        self.flags & TWO_SIDED != 0
    }

    /// The shader of `id`, which the read checked.
    pub(crate) fn shader(&self, id: u32) -> &Shader {
        &self.shaders[usize::try_from(id).expect("a u32 fits usize")]
    }

    /// The vertex material of `id`, which the read checked, or of a pass that names none.
    pub(crate) fn material(&self, id: Option<u32>) -> &VertexMaterial {
        let Some(id) = id else {
            return &VertexMaterial::WHITE;
        };
        &self.materials[usize::try_from(id).expect("a u32 fits usize")]
    }

    /// Refuses a mesh whose lists are not its header's counts, whose indices pass their lists, or
    /// whose positions, normals or opacities are not all finite, which glTF requires, at the
    /// first list that fails: its lists' counts, its triangles' vertices, its floats, then each
    /// pass's ids, colors and stages.
    fn check(&self, triangles: u32, vertices: u32) -> Result<(), W3dError> {
        let vertices = usize::try_from(vertices).expect("a u32 fits usize");
        let triangles = usize::try_from(triangles).expect("a u32 fits usize");
        let geometry = self.flags & GEOMETRY;
        if geometry != 0 && geometry != SKIN {
            return Err(W3dError::Geometry(geometry));
        }
        let counted = |list: W3dList, len: usize, count: usize| {
            (len == count).then_some(()).ok_or(W3dError::Counts(list))
        };
        counted(W3dList::Positions, self.positions.len(), vertices)?;
        counted(W3dList::Normals, self.normals.len(), vertices)?;
        counted(W3dList::Triangles, self.triangles.len(), triangles)?;
        // A skin holds a bone a vertex, and no other mesh holds any.
        let skinned = geometry == SKIN;
        if self.bones.as_ref().map(Vec::len) != skinned.then_some(vertices) {
            return Err(W3dError::Counts(W3dList::Influences));
        }
        let below = |list: W3dList, index: u32, len: usize| {
            let holds = usize::try_from(index).is_ok_and(|index| index < len);
            holds.then_some(()).ok_or(W3dError::Index { list, index })
        };
        for &vertex in self.triangles.as_flattened() {
            below(W3dList::Triangles, vertex, vertices)?;
        }
        let finite = |list: W3dList, vectors: &[[f32; 3]]| {
            let holds = vectors.as_flattened().iter().all(|float| float.is_finite());
            holds.then_some(()).ok_or(W3dError::NotFinite(list))
        };
        finite(W3dList::Positions, &self.positions)?;
        finite(W3dList::Normals, &self.normals)?;
        let mut opacities = self.materials.iter().map(|material| material.opacity);
        if !opacities.all(f32::is_finite) {
            return Err(W3dError::NotFinite(W3dList::Opacities));
        }
        let ids = |list: W3dList, ids: &Indexing, each: usize, len: usize| match ids {
            Indexing::One(id) => below(list, *id, len),
            Indexing::Each(ids) => {
                counted(list, ids.len(), each)?;
                ids.iter().try_for_each(|&id| below(list, id, len))
            }
        };
        // A triangle's texture `NONE` is untextured; `NONE` for all is refused, as
        // `Peek_Texture` would read past its array.
        let stage = |stage: &Stage| {
            let list = W3dList::TextureIds;
            match &stage.textures {
                None => {}
                Some(Indexing::One(id)) => below(list, *id, self.textures.len())?,
                Some(Indexing::Each(ids)) => {
                    counted(list, ids.len(), triangles)?;
                    let mut named = ids.iter().filter(|&&id| id != Stage::NONE);
                    named.try_for_each(|&id| below(list, id, self.textures.len()))?;
                }
            }
            let coordinates = stage.coordinates.len();
            if coordinates == 0 {
                return Ok(());
            }
            counted(W3dList::Coordinates, coordinates, vertices)
        };
        for pass in &self.passes {
            if let Some(materials) = &pass.materials {
                ids(
                    W3dList::MaterialIds,
                    materials,
                    vertices,
                    self.materials.len(),
                )?;
            }
            ids(
                W3dList::ShaderIds,
                &pass.shaders,
                triangles,
                self.shaders.len(),
            )?;
            if let Some(colors) = &pass.colors {
                counted(W3dList::Colors, colors.len(), vertices)?;
            }
            pass.stage.iter().chain(&pass.detail).try_for_each(stage)?;
        }
        Ok(())
    }

    /// `W3dTriStruct`s: each triangle's three vertices, then what the importer does not read.
    fn triangles(fields: &mut W3dFields<'_>) -> Result<Vec<[u32; 3]>, W3dError> {
        Ok(fields
            .records::<32>()?
            .iter()
            .map(|record| {
                let index =
                    |at: usize| u32::from_le_bytes(record[at..at + 4].try_into().expect("4 bytes"));
                [index(0), index(4), index(8)]
            })
            .collect())
    }

    fn vectors(fields: &mut W3dFields<'_>) -> Result<Vec<[f32; 3]>, W3dError> {
        Ok(fields
            .records::<12>()?
            .iter()
            .map(|record| {
                let at =
                    |at: usize| f32::from_le_bytes(record[at..at + 4].try_into().expect("4 bytes"));
                [at(0), at(4), at(8)]
            })
            .collect())
    }

    /// `W3dVertexMaterialStruct`: flags, then ambient, diffuse, specular and emissive colors of
    /// four bytes each, then shininess, opacity and translucency.
    fn vertex_material(body: &[u8]) -> Result<VertexMaterial, W3dError> {
        let mut fields = W3dFields::of(body);
        fields.cursor.u32()?;
        let color = |fields: &mut W3dFields<'_>| -> Result<[u8; 3], W3dError> {
            let bytes = fields.cursor.take(4)?;
            Ok([bytes[0], bytes[1], bytes[2]])
        };
        let ambient = color(&mut fields)?;
        let diffuse = color(&mut fields)?;
        color(&mut fields)?;
        let emissive = color(&mut fields)?;
        fields.cursor.f32()?;
        let opacity = fields.cursor.f32()?;
        Ok(VertexMaterial {
            ambient,
            diffuse,
            emissive,
            opacity,
        })
    }

    fn texture(body: &[u8]) -> Result<Texture, W3dError> {
        let mut name = None;
        let mut flags = 0;
        for chunk in W3dChunks::of(body) {
            let chunk = chunk?;
            let mut fields = W3dFields::of(chunk.body);
            match chunk.id {
                TEXTURE_NAME => name = Some(fields.name(chunk.body.len())?),
                TEXTURE_INFO => flags = fields.cursor.u16()?,
                _ => {}
            }
        }
        Ok(Texture {
            name: name.ok_or(W3dError::Missing(W3dPart::TextureName))?,
            flags,
        })
    }
}

#[cfg(test)]
pub(crate) mod samples;

#[cfg(test)]
mod tests;
