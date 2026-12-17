use std::f64::consts::TAU;

use bevy::ecs::component::Component;
use campfire_client_files::{Axle, WheelSide};

/// On the root of a drawing whose look turns tires, its chassis's wheels as drawn this frame,
/// between their last two steps: the radians its front wheels steer to its left, each wheel's
/// offset up in metres, the metres its drawing rolled, forward positive, and the steps its rear
/// wheels slid, forward positive (02-engine-core.md, A suspension steers and lowers its wheels;
/// 02-engine-core.md, A tire spins the way its drawing moves). What it rolled and slid grows
/// without a turn's wrap, so a tire of any spin draws between two steps the way it went; a double
/// holds a metre's billionth past a billion metres.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct WheelPose {
    pub(crate) steer: f32,
    pub(crate) heights: [f32; 4],
    pub(crate) rolled: f64,
    pub(crate) slid: f64,
}

impl WheelPose {
    /// The place of the wheel of `axle` and `side` among its heights.
    pub(crate) const fn wheel(axle: Axle, side: WheelSide) -> usize {
        match (axle, side) {
            (Axle::Front, WheelSide::Left) => 0,
            (Axle::Front, WheelSide::Right) => 1,
            (Axle::Rear, WheelSide::Left) => 2,
            (Axle::Rear, WheelSide::Right) => 3,
        }
    }

    /// The radians a tire of `axle` turned about its axle, within a turn, as it spins `spin`
    /// radians a metre and its rear `slide` radians more a step slid, as `W3DTruckDraw` turns its
    /// front and its rear tires.
    pub(crate) fn spin(&self, axle: Axle, spin: f32, slide: f32) -> f32 {
        let slid = match axle {
            Axle::Front => 0.0,
            Axle::Rear => f64::from(slide) * self.slid,
        };
        let turned = f64::from(spin) * self.rolled + slid;
        // An angle within a turn, narrowed to a float.
        turned.rem_euclid(TAU) as f32
    }

    /// It `fraction` of the way from `before` to `now`.
    pub(crate) fn between(before: Self, now: Self, fraction: f32) -> Self {
        let single = |from: f32, to: f32| from + (to - from) * fraction;
        let double = |from: f64, to: f64| from + (to - from) * f64::from(fraction);
        Self {
            steer: single(before.steer, now.steer),
            heights: std::array::from_fn(|wheel| single(before.heights[wheel], now.heights[wheel])),
            rolled: double(before.rolled, now.rolled),
            slid: double(before.slid, now.slid),
        }
    }
}
