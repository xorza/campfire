use bevy::app::{App, Plugin, Startup};
use bevy::asset::{Asset, Handle, embedded_asset};
use bevy::gltf::GltfMaterial;
use bevy::image::Image;
use bevy::material::AlphaMode;
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{
    ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline,
    MaterialPlugin, StandardMaterial,
};
use bevy::reflect::Reflect;
use bevy::render::render_resource::{
    AsBindGroup, BlendComponent, BlendFactor, BlendOperation, BlendState, RenderPipelineDescriptor,
    SpecializedMeshPipelineError,
};
use bevy::render::storage::ShaderBuffer;
use bevy::shader::ShaderRef;
use campfire_client_files::{Blend, MaterialExtras, WearerPaint};

use crate::view::fog::MatchFog;
use crate::view::match_colors::MatchColors;

/// The material of a model's glTF material: its standard material, as Bevy draws the glTF
/// material, drawn with its extras' blend, depth write, alpha test and depth bias, which the
/// standard material alone cannot all say, and painted by its mesh's tag, the color its unit
/// wears, and its tint (02-engine-core.md, Match colors in the one material).
pub(crate) type FileMaterial = ExtendedMaterial<StandardMaterial, FileBlend>;

/// What a material's extras say past the standard material: how its color meets what is behind it,
/// whether it writes depth, the alpha below which it is not drawn, 0 for none, how its wearer's
/// color paints it, the match's colors its mesh's tag names, the match's fog and its frame, which darken it
/// where its player's team does not see (02-engine-core.md, The fog is the one material's), and
/// where it stands among the meshes Bevy blends.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, PartialEq)]
#[bind_group_data(FileBlendKey)]
pub(crate) struct FileBlend {
    #[uniform(100)]
    pub(crate) cutoff: f32,
    /// `TINT` and `HUE_MASK`, as its extras' wearer's paint says.
    #[uniform(100)]
    pub(crate) wearer: u32,
    /// 1 where the fog darkens it, 0 for a material that multiplies what is behind it, which the
    /// fog darkened already.
    #[uniform(100)]
    pub(crate) fogged: u32,
    #[storage(101, read_only)]
    pub(crate) colors: Handle<ShaderBuffer>,
    #[texture(102)]
    #[sampler(103)]
    pub(crate) fog: Handle<Image>,
    #[storage(104, read_only)]
    pub(crate) fog_frame: Handle<ShaderBuffer>,
    pub(crate) factors: Factors,
    pub(crate) depth_write: bool,
    pub(crate) order: BlendOrder,
}

/// Where a file material's mesh stands among those Bevy's transparent phase blends, which it
/// orders by their bounds' centres plus their materials' depth bias: by its own, the depth bias
/// both its order's and its depth's; or first of all, as the ground every other mesh stands
/// over, its depth biased by `bias` alone.
#[derive(Reflect, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum BlendOrder {
    ByDistance,
    Ground { bias: i32 },
}

/// How a file material's color meets what is behind it, as its blend factors say.
#[derive(Reflect, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Factors {
    /// It replaces what is behind.
    Replace,
    /// Its color by its alpha, and what is behind by one less it.
    Alpha,
    /// Its color plus what is behind.
    Add,
    /// What is behind times its color.
    Multiply,
    /// Its color plus what is behind times one less its color.
    Screen,
}

/// The pipeline's part of a file material: its factors and depth write.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct FileBlendKey {
    factors: Factors,
    depth_write: bool,
    order: BlendOrder,
}

/// The shader of every file material, embedded in the client by `FileMaterialPlugin`, from this
/// module's directory.
const SHADER: &str = "embedded://campfire_client/view/file_material/file_material.wesl";

/// The bits of a file material's wearer's paint, as its shader reads them.
const TINT: u32 = 1;
const HUE_MASK: u32 = 2;

/// The file materials: their shader, embedded, and their material's plugin.
#[derive(Debug)]
pub(crate) struct FileMaterialPlugin;

impl FileMaterialPlugin {
    /// Adds the plugin to `app` unless a plugin that draws file materials added it before, as
    /// the unit models, the terrain's overlays and the effects each do.
    pub(crate) fn require(app: &mut App) {
        if !app.is_plugin_added::<Self>() {
            app.add_plugins(Self);
        }
    }
}

impl Plugin for FileMaterialPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "file_material.wesl");
        app.add_plugins(MaterialPlugin::<FileMaterial>::default());
        app.add_systems(Startup, MatchFog::clear);
    }
}

impl FileBlend {
    /// Whether a ray passes through it, as Zero Hour's pick passes a mesh whose shader blends with
    /// no alpha test, its headlight beams (`MeshClass::Cast_Ray`, `Is_Alpha`).
    pub(crate) fn lets_rays_through(&self) -> bool {
        self.factors != Factors::Replace && self.cutoff == 0.0
    }

    /// The extras a glTF material of none draws by, as Bevy draws its alpha mode: opaque or
    /// masked, writing depth, or mixed by its alpha, writing none, and painted by no wearer.
    pub(crate) const fn plain(gltf: &GltfMaterial) -> MaterialExtras {
        let (blend, depth_write) = match gltf.alpha_mode {
            AlphaMode::Opaque => (Blend::Opaque, true),
            AlphaMode::Mask(cutoff) => (Blend::Mask { cutoff }, true),
            _ => (Blend::Alpha, false),
        };
        MaterialExtras {
            blend,
            depth_write,
            depth_bias: 0,
            wearer: WearerPaint::NONE,
        }
    }

    /// The material of the glTF material `gltf` with `extras`: the standard material Bevy draws
    /// `gltf` with, its depth bias the extras', in the render phase their blend draws in; and the
    /// extras' blend and wearer's paint, over the match's colors.
    pub(crate) fn material(gltf: &GltfMaterial, extras: MaterialExtras) -> FileMaterial {
        let (alpha_mode, factors, cutoff) = Self::blend(extras.blend);
        ExtendedMaterial {
            base: StandardMaterial {
                depth_bias: extras.depth_bias as f32,
                alpha_mode,
                ..Self::standard(gltf)
            },
            extension: Self {
                cutoff,
                wearer: (u32::from(extras.wearer.tint) * TINT)
                    | (u32::from(extras.wearer.hue_mask) * HUE_MASK),
                fogged: factors.fogged(),
                colors: MatchColors::BUFFER,
                fog: MatchFog::IMAGE,
                fog_frame: MatchFog::FRAME,
                factors,
                depth_write: extras.depth_write,
                order: BlendOrder::ByDistance,
            },
        }
    }

    /// The material the ground draws in, of `base`, opaque and painted by no wearer, so the fog
    /// darkens it as it darkens every model.
    pub(crate) fn opaque(base: StandardMaterial) -> FileMaterial {
        ExtendedMaterial {
            base: StandardMaterial {
                alpha_mode: AlphaMode::Opaque,
                ..base
            },
            extension: Self {
                cutoff: 0.0,
                wearer: 0,
                fogged: Factors::Replace.fogged(),
                colors: MatchColors::BUFFER,
                fog: MatchFog::IMAGE,
                fog_frame: MatchFog::FRAME,
                factors: Factors::Replace,
                depth_write: true,
                order: BlendOrder::ByDistance,
            },
        }
    }

    /// The material a ground's overlays draw in over it, of `base`, blended by its alpha: first
    /// of the blended meshes, so a particle or a unit's blended part over it draws after it
    /// wherever its mesh's centre stands, its depth biased by `bias` over the ground's
    /// quads it shares a depth with.
    pub(crate) fn ground(base: StandardMaterial, bias: i32) -> FileMaterial {
        ExtendedMaterial {
            base: StandardMaterial {
                alpha_mode: AlphaMode::Blend,
                depth_bias: f32::MIN,
                ..base
            },
            extension: Self {
                cutoff: 0.0,
                wearer: 0,
                fogged: Factors::Alpha.fogged(),
                colors: MatchColors::BUFFER,
                fog: MatchFog::IMAGE,
                fog_frame: MatchFog::FRAME,
                factors: Factors::Alpha,
                depth_write: false,
                order: BlendOrder::Ground { bias },
            },
        }
    }

    /// The material a ground's marks draw in over it and its overlays, of `base`, blended by its
    /// alpha: as the overlays, but after them and before every other blended mesh, its depth
    /// biased by `bias` over the ground's quads.
    pub(crate) fn marks(base: StandardMaterial, bias: i32) -> FileMaterial {
        let mut marks = Self::ground(base, bias);
        marks.base.depth_bias = f32::MIN / 2.0;
        marks
    }

    /// The material a water surface draws in over the ground, of `base`, blended by its alpha,
    /// unlit and of both faces: as the ground's marks, but after them.
    pub(crate) fn water(base: StandardMaterial) -> FileMaterial {
        let mut water = Self::ground(
            StandardMaterial {
                unlit: true,
                cull_mode: None,
                ..base
            },
            0,
        );
        water.base.depth_bias = f32::MIN / 4.0;
        water
    }

    /// The material the decals of radii draw in over the ground, of `texture` tinted by each
    /// vertex's color, blended by its alpha and unlit: as the ground's marks, but after the water,
    /// its depth biased by `bias` over the ground's quads (02-engine-core.md, A radius is a decal
    /// on the ground).
    pub(crate) fn decals(texture: Handle<Image>, bias: i32) -> FileMaterial {
        let base = StandardMaterial {
            base_color_texture: Some(texture),
            unlit: true,
            ..StandardMaterial::default()
        };
        let mut decals = Self::ground(base, bias);
        decals.base.depth_bias = f32::MIN / 8.0;
        decals
    }

    /// The material particles of `texture` draw in, in `blend` (02-engine-core.md, Particles run on
    /// the CPU and draw as billboards of the one material): the texture tinted by each vertex's
    /// color, unlit, of both faces, writing no depth, and painted by no wearer.
    pub(crate) fn particles(texture: Handle<Image>, blend: Blend) -> FileMaterial {
        let (alpha_mode, factors, cutoff) = Self::blend(blend);
        ExtendedMaterial {
            base: StandardMaterial {
                base_color_texture: Some(texture),
                unlit: true,
                double_sided: true,
                cull_mode: None,
                alpha_mode,
                ..StandardMaterial::default()
            },
            extension: Self {
                cutoff,
                wearer: 0,
                fogged: factors.fogged(),
                colors: MatchColors::BUFFER,
                fog: MatchFog::IMAGE,
                fog_frame: MatchFog::FRAME,
                factors,
                depth_write: false,
                order: BlendOrder::ByDistance,
            },
        }
    }

    /// The alpha mode, the factors and the alpha test of `blend`.
    const fn blend(blend: Blend) -> (AlphaMode, Factors, f32) {
        match blend {
            Blend::Opaque => (AlphaMode::Opaque, Factors::Replace, 0.0),
            Blend::Mask { cutoff } => (AlphaMode::Mask(cutoff), Factors::Replace, cutoff),
            Blend::Alpha => (AlphaMode::Blend, Factors::Alpha, 0.0),
            Blend::AlphaMask { cutoff } => (AlphaMode::Blend, Factors::Alpha, cutoff),
            Blend::Add => (AlphaMode::Blend, Factors::Add, 0.0),
            Blend::Multiply => (AlphaMode::Blend, Factors::Multiply, 0.0),
            Blend::Screen => (AlphaMode::Blend, Factors::Screen, 0.0),
        }
    }

    /// The standard material of `gltf`, as Bevy's glTF loader draws it: of each field
    /// `bevy_pbr`'s private `standard_material_from_gltf_material` takes in a build of the
    /// features the client's Bevy holds.
    fn standard(gltf: &GltfMaterial) -> StandardMaterial {
        StandardMaterial {
            base_color: gltf.base_color,
            base_color_channel: gltf.base_color_channel.clone(),
            base_color_texture: gltf.base_color_texture.clone(),
            emissive: gltf.emissive,
            emissive_channel: gltf.emissive_channel.clone(),
            emissive_texture: gltf.emissive_texture.clone(),
            perceptual_roughness: gltf.perceptual_roughness,
            metallic: gltf.metallic,
            metallic_roughness_channel: gltf.metallic_roughness_channel.clone(),
            metallic_roughness_texture: gltf.metallic_roughness_texture.clone(),
            reflectance: gltf.reflectance,
            specular_tint: gltf.specular_tint,
            specular_transmission: gltf.specular_transmission,
            thickness: gltf.thickness,
            ior: gltf.ior,
            attenuation_distance: gltf.attenuation_distance,
            attenuation_color: gltf.attenuation_color,
            normal_map_channel: gltf.normal_map_channel.clone(),
            normal_map_texture: gltf.normal_map_texture.clone(),
            occlusion_channel: gltf.occlusion_channel.clone(),
            occlusion_texture: gltf.occlusion_texture.clone(),
            clearcoat: gltf.clearcoat,
            clearcoat_perceptual_roughness: gltf.clearcoat_perceptual_roughness,
            anisotropy_strength: gltf.anisotropy_strength,
            anisotropy_rotation: gltf.anisotropy_rotation,
            double_sided: gltf.double_sided,
            cull_mode: gltf.cull_mode,
            unlit: gltf.unlit,
            alpha_mode: gltf.alpha_mode,
            uv_transform: gltf.uv_transform,
            ..StandardMaterial::default()
        }
    }
}

impl Factors {
    /// 1 where the fog darkens a material of these factors: each but one that multiplies what is
    /// behind it, which the fog darkened already, as a product of the fog's light.
    const fn fogged(self) -> u32 {
        match self {
            Self::Multiply => 0,
            Self::Replace | Self::Alpha | Self::Add | Self::Screen => 1,
        }
    }

    /// The blend of its factors on the color, and the usual blend of alpha; none for replace.
    pub(crate) fn blend(self) -> Option<BlendState> {
        let color = |src_factor, dst_factor| BlendComponent {
            src_factor,
            dst_factor,
            operation: BlendOperation::Add,
        };
        let color = match self {
            Self::Replace => return None,
            Self::Alpha => color(BlendFactor::SrcAlpha, BlendFactor::OneMinusSrcAlpha),
            Self::Add => color(BlendFactor::One, BlendFactor::One),
            Self::Multiply => color(BlendFactor::Zero, BlendFactor::Src),
            Self::Screen => color(BlendFactor::One, BlendFactor::OneMinusSrc),
        };
        Some(BlendState {
            color,
            alpha: BlendComponent::OVER,
        })
    }
}

impl From<&FileBlend> for FileBlendKey {
    fn from(blend: &FileBlend) -> Self {
        Self {
            factors: blend.factors,
            depth_write: blend.depth_write,
            order: blend.order,
        }
    }
}

impl MaterialExtension for FileBlend {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn specialize(
        _: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        let FileBlendKey {
            factors,
            depth_write,
            order,
        } = key.bind_group_data;
        if let Some(depth) = descriptor.depth_stencil.as_mut() {
            depth.depth_write_enabled = Some(depth_write);
            if let BlendOrder::Ground { bias } = order {
                depth.bias.constant = bias;
            }
        }
        if let (Some(blend), Some(fragment)) = (factors.blend(), descriptor.fragment.as_mut()) {
            for target in fragment.targets.iter_mut().flatten() {
                target.blend = Some(blend);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
