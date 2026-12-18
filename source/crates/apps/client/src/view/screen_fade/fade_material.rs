use bevy::asset::Asset;
use bevy::color::{Color, LinearRgba};
use bevy::reflect::TypePath;
use bevy::render::render_resource::{
    AsBindGroup, BlendComponent, BlendFactor, BlendOperation, BlendState, RenderPipelineDescriptor,
};
use bevy::shader::ShaderRef;
use bevy::ui_render::ui_material::{UiMaterial, UiMaterialKey};
use campfire_mode::FadeBlend;

/// The material of a pass of the match's fade: the gray of its level, as the original's 8-bit
/// gray of it, which its blend mixes with the world under it (03-game-scripting.md, A fade is the
/// match's).
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone, PartialEq)]
#[bind_group_data(FadeKey)]
pub(crate) struct FadeMaterial {
    #[uniform(0)]
    gray: LinearRgba,
    blend: FadeBlend,
}

/// The pipeline's key of a fade's material: its blend.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct FadeKey(FadeBlend);

/// The fade's shader, embedded in the client by `ScreenFadePlugin`, from this module's directory.
pub(crate) const SHADER: &str = "embedded://campfire_client/view/screen_fade/fade.wesl";

impl FadeMaterial {
    /// The material of a fade of `blend` at `level`, from 0 to 1, a gray of that share of white
    /// as the screen shows it, so a fade over black shows its level as the original's does.
    pub(crate) fn new(blend: FadeBlend, level: f32) -> Self {
        Self {
            gray: Color::srgb(level, level, level).to_linear(),
            blend,
        }
    }

    /// The blend of a pass of `blend`, the world under it kept whole of its alpha, as
    /// `W3DStatusCircle` draws its quad: the gray added, subtracted, multiplied, or, of a
    /// saturating fade, each of two passes the world times twice the gray.
    pub(crate) const fn blend_state(blend: FadeBlend) -> BlendState {
        let (src_factor, dst_factor, operation) = match blend {
            FadeBlend::Add => (BlendFactor::One, BlendFactor::One, BlendOperation::Add),
            FadeBlend::Subtract => (
                BlendFactor::One,
                BlendFactor::One,
                BlendOperation::ReverseSubtract,
            ),
            FadeBlend::Multiply => (BlendFactor::Zero, BlendFactor::Src, BlendOperation::Add),
            FadeBlend::Saturate => (BlendFactor::Dst, BlendFactor::Src, BlendOperation::Add),
        };
        BlendState {
            color: BlendComponent {
                src_factor,
                dst_factor,
                operation,
            },
            alpha: BlendComponent {
                src_factor: BlendFactor::Zero,
                dst_factor: BlendFactor::One,
                operation: BlendOperation::Add,
            },
        }
    }
}

impl From<&FadeMaterial> for FadeKey {
    fn from(material: &FadeMaterial) -> Self {
        Self(material.blend)
    }
}

impl UiMaterial for FadeMaterial {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn specialize(descriptor: &mut RenderPipelineDescriptor, key: UiMaterialKey<Self>) {
        let fragment = descriptor.fragment.as_mut();
        let target = fragment.and_then(|fragment| fragment.targets.first_mut()?.as_mut());
        let target = target.expect("a UI material's pipeline draws to one target");
        target.blend = Some(Self::blend_state(key.bind_group_data.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fade_blends_its_gray_with_the_world_as_its_kind_says() {
        let color = |blend| FadeMaterial::blend_state(blend).color;
        let component = |src_factor, dst_factor, operation| BlendComponent {
            src_factor,
            dst_factor,
            operation,
        };
        let (one, zero) = (BlendFactor::One, BlendFactor::Zero);
        // Added: world + gray; subtracted: world − gray; multiplied: world × gray; saturated, each
        // pass: world × gray + gray × world.
        assert_eq!(
            color(FadeBlend::Add),
            component(one, one, BlendOperation::Add)
        );
        assert_eq!(
            color(FadeBlend::Subtract),
            component(one, one, BlendOperation::ReverseSubtract)
        );
        assert_eq!(
            color(FadeBlend::Multiply),
            component(zero, BlendFactor::Src, BlendOperation::Add)
        );
        assert_eq!(
            color(FadeBlend::Saturate),
            component(BlendFactor::Dst, BlendFactor::Src, BlendOperation::Add)
        );
        // Every blend keeps the world's alpha.
        let kept = component(zero, one, BlendOperation::Add);
        for blend in [
            FadeBlend::Add,
            FadeBlend::Subtract,
            FadeBlend::Multiply,
            FadeBlend::Saturate,
        ] {
            assert_eq!(FadeMaterial::blend_state(blend).alpha, kept);
        }
        // A level's gray is that share of white as the screen shows it: 0.5 is sRGB's middle gray,
        // whose light is ((0.5 + 0.055) / 1.055)^2.4 = 0.2140411; within a millionth, as Bevy's
        // conversion rounds in `f32`.
        let gray = FadeMaterial::new(FadeBlend::Add, 0.5).gray;
        assert!((gray.red - 0.214_041_1).abs() < 1e-6, "{gray:?}");
    }
}
