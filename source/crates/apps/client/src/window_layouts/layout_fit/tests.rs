use std::num::NonZeroU16;

use bevy::math::Vec2;

use crate::window_layouts::layout_fit::LayoutFit;

#[test]
fn a_layout_scales_by_its_tighter_axis_and_stands_centered() {
    let size = [800, 600].map(|edge| NonZeroU16::new(edge).unwrap());
    // 1600 by 900: 2 across, 1.5 down; at 1.5 it is 1200 by 900, 200 in from each side.
    assert_eq!(
        LayoutFit::of(Vec2::new(1600.0, 900.0), size),
        LayoutFit {
            scale: 1.5,
            offset: Vec2::new(200.0, 0.0),
        }
    );
    // 800 by 1000: 1 across, 5/3 down; at 1 it is 800 by 600, 200 down from the top.
    assert_eq!(
        LayoutFit::of(Vec2::new(800.0, 1000.0), size),
        LayoutFit {
            scale: 1.0,
            offset: Vec2::new(0.0, 200.0),
        }
    );
    // Its own size: 1, at the corner.
    assert_eq!(
        LayoutFit::of(Vec2::new(800.0, 600.0), size),
        LayoutFit {
            scale: 1.0,
            offset: Vec2::ZERO,
        }
    );
}
