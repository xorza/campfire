use campfire_client_files::{Blend, MaterialExtras, WearerPaint};
use campfire_codec::Json;
use campfire_values::PackagePath;
use gltf_json::Material;
use gltf_json::extensions::material::{
    Material as MaterialExtensions, Specular, SpecularFactor, Unlit,
};
use gltf_json::material::{
    AlphaCutoff, AlphaMode, EmissiveFactor, PbrBaseColorFactor, PbrMetallicRoughness,
    StrengthFactor,
};
use gltf_json::texture::WrappingMode;
use gltf_json::validation::Checked;

use crate::gltf::mesh_geometry::TriangleOrder;
use crate::texture::srgb;
use crate::zero_hour::archive_path::ArchivePath;
use crate::zero_hour::error::ModelError;
use crate::zero_hour::format::w3d::w3d_mesh::VertexMaterial;
use crate::zero_hour::format::w3d::w3d_mesh::shader::{
    CUTOFF, DestBlend, DetailColor, NullTexture, Shader, SrcBlend,
};
use crate::zero_hour::install::game_path;

/// What makes one material of a model: its texture, what colors it, its two-sidedness, its depth
/// bias, its layer's order over the pass it covers, and how the color its unit wears paints it, so
/// equal ones share a material.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct MaterialKey {
    pub(super) material_texture: MaterialTexture,
    pub(super) source: Source,
    pub(super) two_sided: bool,
    pub(super) depth_bias: i32,
    pub(super) wearer: WearerPaint,
}

/// What colors a material: a pass's shader and vertex material, or a detail stage's function,
/// whose texture is drawn alone over the pass by its blend.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Source {
    Pass {
        shader: Shader,
        material: VertexMaterial,
    },
    Detail {
        blend: Blend,
    },
}

/// What a material's triangles are drawn with: no texture; a texture's path and wraps; or a
/// texture no archive holds, which the game draws as `MissingTexture`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum MaterialTexture {
    Untextured,
    Texture { path: ArchivePath, flags: u16 },
    Missing,
}

/// A key's material: its glTF material, of no texture yet, the texture it samples, and whether its
/// emissive light samples the texture too.
#[derive(Debug)]
pub(super) struct KeyMaterial {
    pub(super) gltf: Material,
    pub(super) texture: Option<KeyTexture>,
    pub(super) emissive_textured: bool,
}

/// A texture a glTF material samples: its URI from the model's file, and its wraps along `s` and
/// `t`.
#[derive(Debug)]
pub(super) struct KeyTexture {
    pub(super) uri: String,
    pub(super) wrap_s: WrappingMode,
    pub(super) wrap_t: WrappingMode,
}

/// Every material's metallic, roughness and specular factors: a W3D material is lit by its
/// colors alone, with no reflection, as no shader of the game turns its specular on.
const METALLIC: f32 = 0.0;
const ROUGHNESS: f32 = 1.0;
const SPECULAR: f32 = 0.0;

/// `MissingTexture`'s every texel, `0x7FFF00FF`, as glTF's linear factors: red and blue full, no
/// green, and an alpha of 127 of 255, which no sRGB curve bends.
const MISSING: [f32; 4] = [1.0, 0.0, 1.0, 127.0 / 255.0];

/// A texture's clamp flags, `W3DTEXTURE_CLAMP_U` and `_V`.
const CLAMP_U: u16 = 0x0008;
const CLAMP_V: u16 = 0x0010;

impl MaterialKey {
    /// Its material, of the name `name`, of the model whose file is at `model`. It is rough, not
    /// metallic, and of no specular, as no shader of the game turns its specular on; unlit, white
    /// and of no emissive light, when its shader draws its texture alone; unlit, white, of its
    /// opacity and of no wearer's tint, when its emissive light is full in each channel, as the
    /// game clamps a vertex's light to one; its emissive light times its texture, as the game
    /// modulates the texture by the whole of a vertex's light; of `MissingTexture`'s color times
    /// its own in place of a texture no archive holds (09-zero-hour.md, A W3D material becomes
    /// the one material; 09-zero-hour.md, A full emissive light draws the texture alone); and, for
    /// a triangle of no texture under a shader that textures, of what its shader draws of the null
    /// vector. Its extras go in its extension when its shader is more than glTF's material says
    /// (02-engine-core.md, Material extras in a glTF extension).
    pub(super) fn convert(
        &self,
        name: &str,
        model: &PackagePath,
    ) -> Result<KeyMaterial, ModelError> {
        let (blend, depth_write, colors) = match self.source {
            Source::Pass { shader, material } => {
                let blend = pass_blend(shader).ok_or(ModelError::Shader {
                    src: shader.src_blend,
                    dest: shader.dest_blend,
                })?;
                (
                    blend,
                    shader.depth_write,
                    (!shader.is_unlit()).then_some(material),
                )
            }
            Source::Detail { blend } => (blend, false, None),
        };
        let blend = if self.wearer.hue_mask {
            hue_mask_blend(blend)
        } else {
            blend
        };
        let saturated = colors.is_some_and(|material| material.emissive == [u8::MAX; 3]);
        let wearer = WearerPaint {
            tint: self.wearer.tint && !saturated,
            ..self.wearer
        };
        let unlit = colors.is_none() || saturated;
        let (lit_color, lit_emissive) = match colors {
            None => ([1.0; 4], [0.0; 3]),
            Some(material) if saturated => ([1.0, 1.0, 1.0, material.opacity], [0.0; 3]),
            Some(material) => {
                // A tinted material's diffuse is its wearer's color, as the game sets it, which it
                // takes as white before.
                let [r, g, b] = if wearer.tint {
                    [1.0; 3]
                } else {
                    material.diffuse.map(linear)
                };
                let emissive = material.emissive.map(linear);
                ([r, g, b, material.opacity], emissive)
            }
        };
        // A detail stage of no texture samples the null vector too, which its scale makes black
        // and its add leaves as it was.
        let null = match self.source {
            Source::Pass { shader, .. } => shader.null_texture(),
            Source::Detail { .. } => NullTexture::Clear,
        };
        let [r, g, b, _] = lit_color;
        let (base_color, emissive) = match (&self.material_texture, null) {
            (MaterialTexture::Missing, _) => (
                [0, 1, 2, 3].map(|at| lit_color[at] * MISSING[at]),
                [0, 1, 2].map(|at| lit_emissive[at] * MISSING[at]),
            ),
            (MaterialTexture::Untextured, NullTexture::Clear) => ([0.0; 4], [0.0; 3]),
            (MaterialTexture::Untextured, NullTexture::ClearLight) => {
                ([r, g, b, 0.0], lit_emissive)
            }
            (MaterialTexture::Untextured, NullTexture::Light)
            | (MaterialTexture::Texture { .. }, _) => (lit_color, lit_emissive),
        };
        let texture = match &self.material_texture {
            MaterialTexture::Texture { path, flags } => {
                let held = |flag: u16| flags & flag != 0;
                let wrap = |flag| {
                    if held(flag) {
                        WrappingMode::ClampToEdge
                    } else {
                        WrappingMode::Repeat
                    }
                };
                Some(KeyTexture {
                    uri: game_path::relative_uri(model, &game_path::texture(path)?),
                    wrap_s: wrap(CLAMP_U),
                    wrap_t: wrap(CLAMP_V),
                })
            }
            MaterialTexture::Untextured | MaterialTexture::Missing => None,
        };
        let (alpha_mode, alpha_cutoff, gltf_depth_write) = match blend {
            Blend::Opaque => (AlphaMode::Opaque, None, true),
            Blend::Mask { cutoff } => (AlphaMode::Mask, Some(AlphaCutoff(cutoff)), true),
            _ => (AlphaMode::Blend, None, false),
        };
        let says_all = matches!(blend, Blend::Opaque | Blend::Mask { .. } | Blend::Alpha)
            && gltf_depth_write == depth_write
            && self.depth_bias == 0
            && wearer.is_none();
        let extras = (!says_all).then_some(MaterialExtras {
            blend,
            depth_write,
            depth_bias: self.depth_bias,
            wearer,
        });
        let others = extras
            .map(|extras| {
                let value = Json::convert(&extras).expect("a material's extras are a JSON object");
                (MaterialExtras::EXTENSION.to_owned(), value)
            })
            .into_iter()
            .collect();
        let gltf = Material {
            name: Some(name.to_owned()),
            pbr_metallic_roughness: PbrMetallicRoughness {
                base_color_factor: PbrBaseColorFactor(base_color),
                metallic_factor: StrengthFactor(METALLIC),
                roughness_factor: StrengthFactor(ROUGHNESS),
                ..PbrMetallicRoughness::default()
            },
            emissive_factor: EmissiveFactor(emissive),
            alpha_mode: Checked::Valid(alpha_mode),
            alpha_cutoff,
            double_sided: self.two_sided,
            extensions: Some(MaterialExtensions {
                specular: Some(Specular {
                    specular_factor: SpecularFactor(SPECULAR),
                    ..Specular::default()
                }),
                unlit: unlit.then(Unlit::default),
                others,
                ..MaterialExtensions::default()
            }),
            ..Material::default()
        };
        let emissive_textured = texture.is_some() && emissive.iter().any(|&light| light > 0.0);
        Ok(KeyMaterial {
            gltf,
            texture,
            emissive_textured,
        })
    }
}

/// How the color its unit wears paints a material of the mesh `mesh` of a texture of the name
/// `texture`, as `W3DAssetManager::Recolor_Mesh` recolors it: a pass's vertex materials take the
/// worn color when the mesh's name, past its container's and its `.`, starts with `HOUSECOLOR`, of
/// either case, and a texture whose name starts with `ZHCA` is the worn color's hue where its alpha
/// is below one. The game's palette textures, of `ZHCD`, no shipped model uses.
pub(super) fn wearer_paint(mesh: &str, pass: bool, texture: Option<&str>) -> WearerPaint {
    let own = mesh.split_once('.').map_or(mesh, |(_, own)| own);
    let starts = |name: &str, prefix: &str| {
        name.get(..prefix.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(prefix))
    };
    WearerPaint {
        tint: pass && starts(own, "HOUSECOLOR"),
        hue_mask: texture.is_some_and(|texture| starts(texture, "ZHCA")),
    }
}

/// The blend of a pass of `shader`, as the material extras name it; `None` for a pair of factors no
/// shipped shader uses.
pub(super) const fn pass_blend(shader: Shader) -> Option<Blend> {
    Some(
        match (shader.src_blend, shader.dest_blend, shader.alpha_test) {
            (SrcBlend::One, DestBlend::Zero, false) => Blend::Opaque,
            (SrcBlend::One, DestBlend::Zero, true) => Blend::Mask { cutoff: CUTOFF },
            (SrcBlend::SrcAlpha, DestBlend::OneMinusSrcAlpha, false) => Blend::Alpha,
            (SrcBlend::SrcAlpha, DestBlend::OneMinusSrcAlpha, true) => {
                Blend::AlphaMask { cutoff: CUTOFF }
            }
            (SrcBlend::One, DestBlend::One, false) => Blend::Add,
            (SrcBlend::Zero, DestBlend::SrcColor, false) => Blend::Multiply,
            (SrcBlend::One, DestBlend::OneMinusSrcColor, false) => Blend::Screen,
            _ => return None,
        },
    )
}

/// Whether the order of the triangles of a pass of `shader` shows: free for one that blends
/// nothing and writes its depth, as an opaque or alpha-tested one of the game's default depth
/// write, and given for any other, a shader of no shipped blend among them (09-zero-hour.md, An
/// opaque primitive's triangles go in vertex cache order).
pub(super) const fn triangle_order(shader: Shader) -> TriangleOrder {
    match pass_blend(shader) {
        Some(Blend::Opaque | Blend::Mask { .. }) if shader.depth_write => TriangleOrder::Free,
        _ => TriangleOrder::Given,
    }
}

/// The blend of a material of a hue-mask texture, whose alpha is its wearer's mask and no
/// transparency, as the game's recolor makes the texture opaque (`W3DAssetManager`'s
/// `remapAlphaTexture32Bit`): a mask's tests nothing, and an alpha mask's blends by the material's
/// opacity alone (09-zero-hour.md, A hue mask's alpha is no transparency).
const fn hue_mask_blend(blend: Blend) -> Blend {
    match blend {
        Blend::Mask { .. } => Blend::Opaque,
        Blend::AlphaMask { .. } => Blend::Alpha,
        other => other,
    }
}

/// The blend the detail stage of `shader` draws by over its first: none for a function that
/// keeps the first stage alone, as with texturing off; a multiplying blend for scale and an
/// additive one for add, the detail's color drawn alone over the first stage's lit one, as the
/// game mixes them after the lighting (`ShaderClass::Apply`); `Err` with a function no shipped
/// shader uses.
pub(super) const fn detail_blend(shader: Shader) -> Result<Option<Blend>, DetailColor> {
    match shader.detail_color {
        _ if !shader.texturing => Ok(None),
        DetailColor::Disable => Ok(None),
        DetailColor::Scale => Ok(Some(Blend::Multiply)),
        DetailColor::Add => Ok(Some(Blend::Add)),
        other => Err(other),
    }
}

/// An sRGB code as glTF's linear factor: its light, at most 2¹⁶ steps of 2⁻¹⁶.
#[expect(
    clippy::cast_precision_loss,
    reason = "a light is at most 2¹⁶, exact in f32"
)]
fn linear(code: u8) -> f32 {
    srgb::light(code) as f32 / 65_536.0
}

#[cfg(test)]
mod tests;
