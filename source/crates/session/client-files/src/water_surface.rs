use bevy_math::{Vec2, Vec3};
use campfire_values::PackagePath;
use serde::{Deserialize, Serialize};

use crate::error::TerrainFileError;

/// A surface of water drawn over the terrain (02-engine-core.md, Water is a surface of the terrain
/// file): its texture, repeated, none to draw its color alone; its color, red, green and blue
/// from 0 to 1, drawn unlit; how far its texture flows each second, in repeats; and its
/// triangles, each of its vertices, counter-clockwise seen from above, blended by each vertex's
/// opacity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WaterSurface {
    pub texture: Option<PackagePath>,
    pub color: [f32; 3],
    pub flow: Vec2,
    pub vertices: Vec<WaterVertex>,
    pub triangles: Vec<[u32; 3]>,
}

/// A water surface's vertex: its point on the engine's axes, its texture's coordinates, in
/// repeats, `u` right and `v` down, and its opacity, from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WaterVertex {
    pub position: Vec3,
    pub uv: Vec2,
    pub opacity: f32,
}

impl WaterSurface {
    /// An error unless its color is from 0 to 1, its flow, every point and every coordinate are
    /// finite, every opacity is from 0 to 1, and every triangle names vertices it holds.
    pub(crate) fn check(&self) -> Result<(), TerrainFileError> {
        if !self
            .color
            .iter()
            .all(|channel| (0.0..=1.0).contains(channel))
        {
            return Err(TerrainFileError::WaterColor);
        }
        let held = |vertex: &WaterVertex| {
            vertex.position.is_finite()
                && vertex.uv.is_finite()
                && (0.0..=1.0).contains(&vertex.opacity)
        };
        if !self.flow.is_finite() || !self.vertices.iter().all(held) {
            return Err(TerrainFileError::WaterVertex);
        }
        let count = self.vertices.len();
        let past = |triangle: &[u32; 3]| triangle.iter().any(|&at| at as usize >= count);
        match self.triangles.iter().position(past) {
            Some(at) => Err(TerrainFileError::WaterTriangle(at)),
            None => Ok(()),
        }
    }
}
