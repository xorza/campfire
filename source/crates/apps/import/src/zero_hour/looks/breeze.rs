use std::f32::consts::PI;

use campfire_client_files::{SwayFrame, SwayLook, SwayLookFields};

use crate::zero_hour::format::{game_float, game_frames};

/// The breeze a match starts with, as `ScriptEngine::reset` sets it, which only a map's script
/// changes: the way it blows, in radians from the game's `x` toward its `y`, the lean and the
/// swing it gives a swaying drawing, in radians, the frames of a swing, and the share each
/// drawing's factors spread over.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Breeze {
    direction: f32,
    intensity: f32,
    lean: f32,
    period: f32,
    randomness: f32,
}

impl Breeze {
    pub(crate) const START: Self = Self {
        direction: PI / 3.0,
        intensity: 0.07 * PI / 4.0,
        lean: 0.07 * PI / 4.0,
        period: game_frames::PER_SECOND * 5.0,
        randomness: 0.2,
    };

    /// The sway it gives a drawing in `frame` (02-engine-core.md, A drawing sways in the breeze):
    /// in the world, the tree buffer's, toward the way it blows, as `W3DTreeBuffer::updateSway` sets
    /// its offsets along its direction; in a drawing's own frame, a `SwayClientUpdate`'s, toward
    /// that way's mirror across the diagonal, as `clientUpdate` turns about `x` by its `x` and
    /// about `y` by its `y`; each on the engine's ground, its `z` the game's `-y`.
    pub(crate) fn sway(self, frame: SwayFrame) -> SwayLook {
        let num = |value: f32| game_float::to_num(value).expect("the breeze's numbers hold");
        let (y, x) = libm::sincosf(self.direction);
        let toward = match frame {
            SwayFrame::World => [x, y],
            SwayFrame::Own => [y, x],
        };
        let fields = SwayLookFields {
            toward: [num(toward[0]), num(-toward[1])],
            frame,
            lean: num(self.lean),
            swing: num(self.intensity),
            period_s: num(self.period / game_frames::PER_SECOND),
            spread: num(self.randomness),
        };
        SwayLook::new(fields).expect("the breeze blows a way, of a period and a narrow spread")
    }
}

#[cfg(test)]
mod tests {
    use campfire_math::Num;

    use super::*;

    #[test]
    fn the_starting_breeze_sways_a_tree_toward_its_way_and_a_swaying_prop_toward_its_mirror() {
        let num = |value: f32| game_float::to_num(value).unwrap();
        let world = Breeze::START.sway(SwayFrame::World);
        let own = Breeze::START.sway(SwayFrame::Own);
        // π/3 from x toward y: (0.5, 0.866…) on the game's ground, (0.5, −0.866…) on the
        // engine's; its mirror (0.866…, 0.5), (0.866…, −0.5).
        let (sin, cos) = libm::sincosf(PI / 3.0);
        assert_eq!(world.toward(), [num(cos), num(-sin)]);
        assert_eq!(own.toward(), [num(sin), num(-cos)]);
        assert_eq!(
            [world.frame(), own.frame()],
            [SwayFrame::World, SwayFrame::Own]
        );
        // 0.07π/4 of lean and of swing, a swing each 150 frames, 5 s, and a spread of 0.2.
        for sway in [world, own] {
            assert_eq!(sway.lean(), num(0.07 * PI / 4.0));
            assert_eq!(sway.swing(), num(0.07 * PI / 4.0));
            assert_eq!(sway.period_s(), Num::int(5));
            assert_eq!(sway.spread(), num(0.2));
        }
    }
}
