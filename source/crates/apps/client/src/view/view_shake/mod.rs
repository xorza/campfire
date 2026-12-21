use std::f32::consts::TAU;

use bevy::ecs::resource::Resource;
use bevy::math::Vec2;
use campfire_client_files::ShakeCarry;

use crate::view::view_dice::ViewDice;

/// The shake of the view (12-client.md, A shake is an effect's): its strength, the way it
/// pushes along the ground, and the offset of the camera and its pivot it gave at its last step,
/// as `W3DView`'s shake, of the carry of the mode's effects file. The effects add to it and step
/// it, and the camera stands at its offset.
#[derive(Resource, Debug)]
pub(crate) struct ViewShake {
    carry: Option<ShakeCarry>,
    strength: f32,
    way: Vec2,
    offset: Vec2,
    dice: ViewDice,
}

impl ViewShake {
    /// A still view of shakes that carry as `carry`, none when no effect shakes it, its angles
    /// drawn from `seed`.
    pub(crate) const fn new(carry: Option<ShakeCarry>, seed: u64) -> Self {
        Self {
            carry,
            strength: 0.0,
            way: Vec2::X,
            offset: Vec2::ZERO,
            dice: ViewDice::new(seed),
        }
    }

    /// Shakes the view looking at `pivot` by `strength` at `epicenter`, both on the ground: draws
    /// the way it pushes, then, within the carry's range, adds the strength times the share of
    /// the range the distance leaves, the view's strength at most the carry's most
    /// (`W3DView::shake`, which draws its angle before it knows the range).
    pub(crate) fn add(&mut self, strength: f32, epicenter: Vec2, pivot: Vec2) {
        debug_assert!(strength > 0.0, "a shake has a strength");
        let Some(carry) = self.carry else {
            return;
        };
        let angle = self.dice.between(0.0, TAU);
        self.way = Vec2::from_angle(angle);
        let distance = epicenter.distance(pivot);
        if distance > carry.range {
            return;
        }
        let added = strength * (1.0 - distance / carry.range);
        self.strength = (self.strength + added).min(carry.most);
    }

    /// Steps the shake (`W3DView::stepView`): above the still, the offset is the strength along
    /// the way, then the strength keeps its share and the way turns half a turn; at or below it,
    /// the strength and the offset are none.
    pub(crate) fn step(&mut self) {
        let Some(carry) = self.carry else {
            return;
        };
        if self.strength > carry.still {
            self.offset = self.way * self.strength;
            self.strength *= carry.keep;
            self.way = -self.way;
        } else {
            self.strength = 0.0;
            self.offset = Vec2::ZERO;
        }
    }

    /// The offset along the ground of the camera and its pivot, `x` and `z`.
    pub(crate) const fn offset(&self) -> Vec2 {
        self.offset
    }
}

#[cfg(test)]
mod tests;
