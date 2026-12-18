use bevy::asset::RenderAssetUsages;
use bevy::image::{Image, ImageSampler};
use bevy::math::{Vec2, Vec3};
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use campfire_client_files::MapLights;

/// A ground's light baked at its grid's samples, a texel each, as a fixed-function renderer lights
/// a vertex and as `doTheLight` lights each of the terrain's (02-engine-core.md, The terrain's
/// light is baked at its samples): the ambient color plus each light's color times its share at
/// the sample's normal, the dot of the normal and the way back to the light, held from 0 to 1,
/// each channel then held from 0 to 1 and truncated to a byte, an sRGB code, which the light's
/// colors are. A light's direction is taken as its file gives it, as the game dots its light's
/// position unnormalized.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GroundLight {
    columns: u32,
    rows: u32,
    texels: Vec<u8>,
}

impl GroundLight {
    /// The light of `lights` at each sample of `normals`, `columns` a row.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a channel held from 0 to 1 and scaled to 255 truncates to its byte, as the game's"
    )]
    pub(crate) fn of(normals: &[Vec3], columns: usize, lights: &MapLights) -> Self {
        debug_assert!(columns > 0, "a grid has a column");
        debug_assert!(
            normals.len().is_multiple_of(columns),
            "a grid's samples fill its rows"
        );
        let mut texels = Vec::with_capacity(normals.len() * 4);
        for normal in normals {
            let mut shade = Vec3::from_array(lights.ambient());
            for light in lights.lights() {
                let share = (-light.direction).dot(*normal).clamp(0.0, 1.0);
                shade += share * Vec3::from_array(light.color);
            }
            let [red, green, blue] = shade.clamp(Vec3::ZERO, Vec3::ONE).to_array();
            texels.extend([red, green, blue].map(|channel| (channel * 255.0) as u8));
            texels.push(u8::MAX);
        }
        let sides = [columns, normals.len() / columns]
            .map(|side| u32::try_from(side).expect("a grid's side fits u32"));
        Self {
            columns: sides[0],
            rows: sides[1],
            texels,
        }
    }

    /// The coordinates in its image of the sample of `column` and `row`: its texel's center.
    #[expect(
        clippy::cast_precision_loss,
        reason = "a grid's columns and rows lie far below 2²⁴, exact in an f32"
    )]
    pub(crate) fn at(columns: usize, rows: usize, column: usize, row: usize) -> Vec2 {
        let [column, row, columns, rows] = [column, row, columns, rows].map(|at| at as f32);
        Vec2::new((column + 0.5) / columns, (row + 0.5) / rows)
    }

    /// Its image, sRGB codes the GPU reads as linear light, filtered linearly between samples, in
    /// the render world alone.
    pub(crate) fn into_image(self) -> Image {
        let size = Extent3d {
            width: self.columns,
            height: self.rows,
            depth_or_array_layers: 1,
        };
        let mut image = Image::new(
            size,
            TextureDimension::D2,
            self.texels,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::RENDER_WORLD,
        );
        image.sampler = ImageSampler::linear();
        image
    }
}
