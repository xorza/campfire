use bevy::asset::{Asset, Handle};
use bevy::image::Image;
use bevy::math::{UVec4, Vec2, Vec3, Vec4};
use bevy::reflect::TypePath;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;
use bevy::ui_render::ui_material::UiMaterial;

use crate::view::minimap::{Frame, VIEW};

/// The minimap's material: the terrain lit by the fog, the units and the radar events' marks over
/// it by their alpha, and the camera's view over both, which its shader composes, so a camera that
/// moves writes no texture (12-client.md, The minimap draws in layers).
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub(crate) struct MinimapMaterial {
    #[texture(0)]
    #[sampler(1)]
    pub(crate) ground: Handle<Image>,
    /// The units and the marks, each color multiplied by its alpha.
    #[texture(2)]
    #[sampler(3)]
    pub(crate) overlay: Handle<Image>,
    #[uniform(4)]
    pub(crate) view: ViewBox,
}

/// The camera's view on the minimap: each of its four sides' part within the minimap, from the
/// center of its first texel to its last's, in texels across and down, those of `shown` alone, and
/// its color, as the minimap's sRGB bytes give it.
#[derive(ShaderType, Debug, Clone, Copy, PartialEq)]
pub(crate) struct ViewBox {
    sides: [Vec4; 4],
    shown: UVec4,
    color: Vec4,
}

/// The minimap's shader, embedded in the client by `MinimapPlugin`, from this module's directory.
pub(crate) const SHADER: &str = "embedded://campfire_client/view/minimap/minimap.wesl";

impl ViewBox {
    /// No view, as a camera that looks at no ground shows.
    pub(crate) const NONE: Self = Self {
        sides: [Vec4::ZERO; 4],
        shown: UVec4::ZERO,
        color: Vec4::ZERO,
    };

    /// The view through `corners`, in turn round it, on a minimap of `side` texels across that
    /// `frame` places: each side cut on the minimap's rectangle and stepped between the texels of
    /// its two ends (12-client.md, A segment is clipped before it becomes cells); none of a camera
    /// whose view meets no ground.
    pub(crate) fn of(frame: Frame, side: usize, corners: Option<[Vec2; 4]>) -> Self {
        let Some(corners) = corners else {
            return Self::NONE;
        };
        let mut view = Self {
            color: Vec3::from_array(VIEW.map(|channel| f32::from(channel) / 255.0)).extend(1.0),
            ..Self::NONE
        };
        for at in 0..4 {
            if let Some(ends) = frame.clip(side, corners[at], corners[(at + 1) % 4]) {
                let [from, to] = ends.map(|[x, y]| Vec2::new(x as f32, y as f32) + 0.5);
                view.sides[at] = Vec4::new(from.x, from.y, to.x, to.y);
                view.shown[at] = 1;
            }
        }
        view
    }
}

impl UiMaterial for MinimapMaterial {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
}

#[cfg(test)]
mod tests {
    use bevy::shader::ShaderCacheError;
    use bevy::ui_render::UiMaterialPlugin;

    use super::*;
    use crate::test_shaders::Shaders;

    #[test]
    fn a_view_lays_each_side_between_the_centers_of_its_ends_cut_at_the_edge() {
        // 64 cells over x 0 to 640 by z 0 to 640: cells of 10 m. A view with a corner 10⁹ m east
        // lays the sides of the outline cut by hand where its two sides leave the grid: from
        // (320, 100) and (320, 540) toward (10⁹, 320), a rise of 220 m over 10⁹ m, they leave at
        // the east edge 2 × 10⁻⁴ m short of their rows; each between the centers of its texels.
        let frame = Frame {
            corner: Vec2::ZERO,
            size: Vec2::splat(640.0),
        };
        let corners = [(320.0, 100.0), (1e9, 320.0), (320.0, 540.0), (100.0, 320.0)];
        let view = ViewBox::of(frame, 64, Some(corners.map(Vec2::from)));
        let sides = [
            [32.5, 10.5, 63.5, 10.5],
            [63.5, 53.5, 32.5, 54.5],
            [32.5, 54.5, 10.5, 32.5],
            [10.5, 32.5, 32.5, 10.5],
        ];
        assert_eq!(view.sides, sides.map(Vec4::from_array));
        assert_eq!(view.shown, UVec4::ONE);
        assert_eq!(view.color, Vec4::ONE);
        // A side wholly past the grid shows none; a camera that looks at no ground, no side.
        let past = [(700.0, 0.0), (800.0, 0.0), (800.0, 100.0), (10.0, 10.0)];
        let view = ViewBox::of(frame, 64, Some(past.map(Vec2::from)));
        assert_eq!(view.shown, UVec4::new(0, 0, 1, 1));
        assert_eq!(ViewBox::of(frame, 64, None), ViewBox::NONE);
    }

    #[test]
    fn the_shader_composes_and_validates() {
        let mut shaders = Shaders::new(UiMaterialPlugin::<MinimapMaterial>::default());
        let shader = include_str!("minimap.wesl");
        let composed = shaders.compose(1, shader, SHADER, &[]);
        assert!(composed.is_ok(), "{composed:?}");
        // A field its view lacks fails it, as wgpu's validation does.
        let misspelled = shader.replace("view.shown[side]", "view.drawn[side]");
        assert!(matches!(
            shaders.compose(2, &misspelled, SHADER, &[]),
            Err(ShaderCacheError::CreateShaderModule(_))
        ));
    }
}
