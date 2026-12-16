use crate::zero_hour::format::w3d::error::{W3dError, W3dPart};
use crate::zero_hour::format::w3d::w3d_chunks::W3dChunks;
use crate::zero_hour::format::w3d::w3d_fields::W3dFields;

/// A material pass: its vertex material, shader and color of each vertex or triangle, its first
/// texture stage, and its second, the detail stage, which its shaders' detail functions mix in.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct MaterialPass {
    /// By vertex; none for a pass that names none, each of whose vertices takes
    /// `VertexMaterial::WHITE` (09-zero-hour.md, A pass that names no vertex material is white).
    pub(crate) materials: Option<Indexing>,
    /// By triangle.
    pub(crate) shaders: Indexing,
    /// Each vertex's red, green, blue and alpha.
    pub(crate) colors: Option<Vec<[u8; 4]>>,
    pub(crate) stage: Option<Stage>,
    pub(crate) detail: Option<Stage>,
}

/// A texture stage: its texture of each triangle, [`Stage::NONE`] for a triangle with none, and
/// none at all for a stage that names no texture, which the game draws as a triangle of none
/// (09-zero-hour.md, A stage that names no texture draws none); and each vertex's `u, v`, `v` as
/// the file holds it, none if the file holds none, where the game samples every vertex at `0, 0`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Stage {
    pub(crate) textures: Option<Indexing>,
    pub(crate) coordinates: Vec<[f32; 2]>,
}

/// An index into a list: one for all, or one for each vertex or triangle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Indexing {
    One(u32),
    Each(Vec<u32>),
}

pub(super) const VERTEX_MATERIAL_IDS: u32 = 0x39;
pub(super) const SHADER_IDS: u32 = 0x3A;
pub(super) const COLORS: u32 = 0x3B;
pub(super) const TEXTURE_STAGE: u32 = 0x48;
pub(super) const TEXTURE_IDS: u32 = 0x49;
pub(super) const STAGE_COORDINATES: u32 = 0x4A;

/// The texture stages a pass holds, `MeshMatDescClass::MAX_TEX_STAGES`.
const STAGES: usize = 2;

impl MaterialPass {
    /// A pass, each of its lists from the first chunk that holds it: `MeshModelClass` reads a later
    /// one into the alternate material, which a draw's default look does not show. A pass of no
    /// shader ids is refused.
    pub(super) fn read(body: &[u8]) -> Result<Self, W3dError> {
        let mut materials = None;
        let mut shaders = None;
        let mut colors = None;
        let mut stages = Vec::with_capacity(STAGES);
        for chunk in W3dChunks::of(body) {
            let chunk = chunk?;
            let mut fields = W3dFields::of(chunk.body);
            match chunk.id {
                VERTEX_MATERIAL_IDS if materials.is_none() => {
                    materials = Some(Indexing::of(fields.u32s()?)?);
                }
                SHADER_IDS if shaders.is_none() => shaders = Some(Indexing::of(fields.u32s()?)?),
                COLORS if colors.is_none() => colors = Some(fields.records::<4>()?.to_vec()),
                // Each stage is the next, as `read_texture_stage` counts them; the game holds two.
                TEXTURE_STAGE if stages.len() == STAGES => return Err(W3dError::Stages),
                TEXTURE_STAGE => stages.push(Stage::read(chunk.body)?),
                _ => {}
            }
        }
        let mut stages = stages.into_iter();
        Ok(Self {
            materials,
            shaders: shaders.ok_or(W3dError::Missing(W3dPart::ShaderIds))?,
            colors,
            stage: stages.next(),
            detail: stages.next(),
        })
    }
}

impl MaterialPass {
    /// The vertex material's id of vertex `at`, none in a pass that names none.
    pub(crate) fn material(&self, at: usize) -> Option<u32> {
        Some(self.materials.as_ref()?.get(at))
    }
}

impl Stage {
    /// A triangle's texture id when it has none, as `read_texture_ids` skips it.
    pub(crate) const NONE: u32 = u32::MAX;

    /// Its coordinates over `vertices` vertices as the game reads them, `V` as `1 − V`, D3D's
    /// texture origin at the top, which is glTF's too. A stage with no coordinates samples `0, 0`
    /// at every vertex, D3D's and glTF's alike.
    pub(crate) fn game_coordinates(&self, vertices: usize) -> Vec<[f32; 2]> {
        if self.coordinates.is_empty() {
            vec![[0.0; 2]; vertices]
        } else {
            self.coordinates
                .iter()
                .map(|&[u, v]| [u, 1.0 - v])
                .collect()
        }
    }

    /// A stage, its texture ids and its coordinates each from the first chunk that holds them.
    fn read(body: &[u8]) -> Result<Self, W3dError> {
        let mut textures = None;
        let mut coordinates = None;
        for chunk in W3dChunks::of(body) {
            let chunk = chunk?;
            let mut fields = W3dFields::of(chunk.body);
            match chunk.id {
                TEXTURE_IDS if textures.is_none() => {
                    textures = Some(Indexing::of(fields.u32s()?)?);
                }
                STAGE_COORDINATES if coordinates.is_none() => {
                    let pairs = fields.records::<8>()?.iter().map(|record| {
                        let [u, v] = *record.as_chunks::<4>().0 else {
                            unreachable!("8 bytes are two floats");
                        };
                        [f32::from_le_bytes(u), f32::from_le_bytes(v)]
                    });
                    coordinates = Some(pairs.collect());
                }
                _ => {}
            }
        }
        Ok(Self {
            textures,
            coordinates: coordinates.unwrap_or_default(),
        })
    }

    /// The texture of triangle `at`, if it has one.
    pub(crate) fn texture(&self, at: usize) -> Option<u32> {
        let id = self.textures.as_ref()?.get(at);
        (id != Self::NONE).then_some(id)
    }
}

impl Indexing {
    /// One id for all if the chunk holds one, else one each.
    fn of(ids: impl IntoIterator<Item = u32>) -> Result<Self, W3dError> {
        let ids: Vec<u32> = ids.into_iter().collect();
        match ids[..] {
            [] => Err(W3dError::Missing(W3dPart::Ids)),
            [one] => Ok(Self::One(one)),
            _ => Ok(Self::Each(ids)),
        }
    }

    /// The id of vertex or triangle `at`.
    pub(crate) fn get(&self, at: usize) -> u32 {
        match self {
            Self::One(id) => *id,
            Self::Each(ids) => ids[at],
        }
    }
}
