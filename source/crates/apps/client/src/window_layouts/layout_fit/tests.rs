use std::num::NonZeroU16;

use bevy::math::Vec2;

use crate::window_layouts::layout_fit::{LayoutAnchor, LayoutFit};

#[test]
fn a_layout_scales_by_its_tighter_axis_and_stands_centered_across_and_as_anchored_down() {
    let size = [800, 600].map(|edge| NonZeroU16::new(edge).unwrap());
    // 1600 by 900: 2 across, 1.5 down; at 1.5 it is 1200 by 900, 200 in from each side.
    assert_eq!(
        LayoutFit::of(Vec2::new(1600.0, 900.0), size, LayoutAnchor::Center),
        LayoutFit {
            scale: 1.5,
            offset: Vec2::new(200.0, 0.0),
        }
    );
    // 800 by 1000: 1 across, 5/3 down; at 1 it is 800 by 600, 200 down from the top, or, on the
    // bottom, 400 down, its bottom the window's.
    assert_eq!(
        LayoutFit::of(Vec2::new(800.0, 1000.0), size, LayoutAnchor::Center),
        LayoutFit {
            scale: 1.0,
            offset: Vec2::new(0.0, 200.0),
        }
    );
    assert_eq!(
        LayoutFit::of(Vec2::new(800.0, 1000.0), size, LayoutAnchor::Bottom),
        LayoutFit {
            scale: 1.0,
            offset: Vec2::new(0.0, 400.0),
        }
    );
    // 3840 by 1080, as a wide screen: 4.8 across, 1.8 down; at 1.8 it is 1440 by 1080, 1200 in
    // from each side, its bottom on the window's with no room down.
    assert_eq!(
        LayoutFit::of(Vec2::new(3840.0, 1080.0), size, LayoutAnchor::Bottom),
        LayoutFit {
            scale: 1.8,
            offset: Vec2::new(1200.0, 0.0),
        }
    );
    // In the bottom right corner, all its room to its left, so its right edge is the window's.
    assert_eq!(
        LayoutFit::of(Vec2::new(3840.0, 1080.0), size, LayoutAnchor::BottomRight),
        LayoutFit {
            scale: 1.8,
            offset: Vec2::new(2400.0, 0.0),
        }
    );
    assert_eq!(
        LayoutFit::of(Vec2::new(800.0, 1000.0), size, LayoutAnchor::BottomRight),
        LayoutFit {
            scale: 1.0,
            offset: Vec2::new(0.0, 400.0),
        }
    );
    // Its own size: 1, at the corner.
    assert_eq!(
        LayoutFit::of(Vec2::new(800.0, 600.0), size, LayoutAnchor::Bottom),
        LayoutFit {
            scale: 1.0,
            offset: Vec2::ZERO,
        }
    );
}
