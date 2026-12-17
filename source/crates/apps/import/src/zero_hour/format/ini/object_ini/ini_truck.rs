use campfire_client_files::{Axle, WheelSide};

use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;

/// A truck draw's tires, as `W3DTruckDraw`, the `W3DOverlordTruckDraw` that extends it and
/// `W3DTankTruckDraw` read them: each tire's bone by its place, as written, none for one it does
/// not name, a `W3DTankTruckDraw` of no mid mid pair; its `TireRotationMultiplier` and its
/// `PowerslideRotationAddition`, each 0 by default; and its `PowerslideSpray`, none by default.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct IniTruck {
    pub(crate) bones: [Option<String>; TireBone::ALL.len()],
    pub(crate) rotation: f32,
    pub(crate) powerslide: f32,
    pub(crate) spray: Option<String>,
    draw: TruckDraw,
}

/// Which truck draw a module is: a `W3DTruckDraw` or a `W3DOverlordTruckDraw`, or a
/// `W3DTankTruckDraw`, which reads no mid mid pair.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TruckDraw {
    Truck,
    TankTruck,
}

/// A tire bone's place among a truck draw's fields, each pair left first: the front, the rear,
/// and the mid front, mid rear and mid mid pairs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TireBone {
    LeftFront,
    RightFront,
    LeftRear,
    RightRear,
    MidLeftFront,
    MidRightFront,
    MidLeftRear,
    MidRightRear,
    MidLeftMid,
    MidRightMid,
}

impl IniTruck {
    /// A truck draw of `draw`, of no field yet.
    pub(crate) const fn new(draw: TruckDraw) -> Self {
        Self {
            bones: [const { None }; TireBone::ALL.len()],
            rotation: 0.0,
            powerslide: 0.0,
            spray: None,
            draw,
        }
    }

    /// Reads a line of a draw module of the truck's fields: whether it is one.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        match word {
            "tirerotationmultiplier" => self.rotation = at.real()?,
            "powersliderotationaddition" => self.powerslide = at.real()?,
            "powerslidespray" => self.spray = Some(at.value()?.to_owned()),
            _ => {
                let bone = TireBone::ALL.into_iter().find(|bone| {
                    bone.word() == word
                        && (self.draw == TruckDraw::Truck
                            || !matches!(bone, TireBone::MidLeftMid | TireBone::MidRightMid))
                });
                let Some(bone) = bone else {
                    return Ok(false);
                };
                self.bones[bone as usize] = Some(at.value()?.to_owned());
            }
        }
        Ok(true)
    }
}

impl TireBone {
    pub(crate) const ALL: [Self; 10] = [
        Self::LeftFront,
        Self::RightFront,
        Self::LeftRear,
        Self::RightRear,
        Self::MidLeftFront,
        Self::MidRightFront,
        Self::MidLeftRear,
        Self::MidRightRear,
        Self::MidLeftMid,
        Self::MidRightMid,
    ];

    /// The pairs of its places, left and right: the front and the rear, whose left turns alone,
    /// then the mid pairs, which turn both or neither.
    pub(crate) const PAIRS: [[Self; 2]; 5] = [
        [Self::LeftFront, Self::RightFront],
        [Self::LeftRear, Self::RightRear],
        [Self::MidLeftFront, Self::MidRightFront],
        [Self::MidLeftRear, Self::MidRightRear],
        [Self::MidLeftMid, Self::MidRightMid],
    ];

    /// Its field's word, in lowercase.
    const fn word(self) -> &'static str {
        match self {
            Self::LeftFront => "leftfronttirebone",
            Self::RightFront => "rightfronttirebone",
            Self::LeftRear => "leftreartirebone",
            Self::RightRear => "rightreartirebone",
            Self::MidLeftFront => "midleftfronttirebone",
            Self::MidRightFront => "midrightfronttirebone",
            Self::MidLeftRear => "midleftreartirebone",
            Self::MidRightRear => "midrightreartirebone",
            Self::MidLeftMid => "midleftmidtirebone",
            Self::MidRightMid => "midrightmidtirebone",
        }
    }

    /// The axle it turns with: the front for the front and the mid front pairs, as
    /// `W3DTruckDraw` turns them, else the rear.
    pub(crate) const fn axle(self) -> Axle {
        match self {
            Self::LeftFront | Self::RightFront | Self::MidLeftFront | Self::MidRightFront => {
                Axle::Front
            }
            Self::LeftRear
            | Self::RightRear
            | Self::MidLeftRear
            | Self::MidRightRear
            | Self::MidLeftMid
            | Self::MidRightMid => Axle::Rear,
        }
    }

    /// The side of its unit it stands on.
    pub(crate) const fn side(self) -> WheelSide {
        match self {
            Self::LeftFront
            | Self::LeftRear
            | Self::MidLeftFront
            | Self::MidLeftRear
            | Self::MidLeftMid => WheelSide::Left,
            Self::RightFront
            | Self::RightRear
            | Self::MidRightFront
            | Self::MidRightRear
            | Self::MidRightMid => WheelSide::Right,
        }
    }

    /// Whether it is of the front or the rear pair, whose right turns only with its left, and
    /// whose left turns alone; a mid pair's turns both or neither.
    pub(crate) const fn outer(self) -> bool {
        matches!(
            self,
            Self::LeftFront | Self::RightFront | Self::LeftRear | Self::RightRear
        )
    }
}
