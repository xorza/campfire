use campfire_math::Num;
use serde::{Deserialize, Serialize};

/// The tires a look turns as its unit drives, as Zero Hour's `W3DTruckDraw` turns its tire bones
/// (02-engine-core.md, A look's tires turn as its unit drives): its tire nodes, the radians a
/// tire spins for each metre its drawing moves, and the radians its rear tires spin more each
/// step its unit turned the step before, its slide.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TireLook {
    pub nodes: Vec<Tire>,
    pub spin: Num,
    pub slide: Num,
}

/// A tire: the name of its node, its axle and its side.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tire {
    pub node: String,
    pub axle: Axle,
    pub side: WheelSide,
}

/// A tire's axle: the front's steer, and each lowers by its own share of its chassis's tilt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Axle {
    Front,
    Rear,
}

/// The side of its unit a tire stands on, as its drawing faces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WheelSide {
    Left,
    Right,
}
