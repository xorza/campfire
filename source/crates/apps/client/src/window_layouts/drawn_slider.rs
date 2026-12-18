use bevy::camera::visibility::Visibility;
use bevy::ecs::change_detection::DetectChangesMut;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::query::Changed;
use bevy::ecs::system::{Commands, Query};
use bevy::ui::widget::{ImageNode, NodeImageMode};
use bevy::ui::{Node, PositionType, Val};
use bevy::ui_widgets::{
    Slider as SliderWidget, SliderOrientation, SliderPrecision, SliderRange, SliderStep,
    SliderThumb, SliderValue, TrackClick, slider_self_update,
};
use campfire_client_files::{PixelRect, Slider};

use crate::window_layouts::layout_sources::LayoutSources;

/// A slider's parts, on its window's entity: its row of boxes, each drawing its filled or its
/// empty image, its row of highlight's boxes, shown under the pointer, and its thumb, which
/// draws nothing and which a drag moves (02-engine-core.md, A slider is a row of boxes).
#[derive(Component, Debug)]
pub(crate) struct DrawnSlider {
    row: SliderRow,
    least: i32,
    most: i32,
    boxes: Vec<Entity>,
    filled: ImageNode,
    empty: ImageNode,
    hilite: Option<Entity>,
    thumb: Entity,
    thumb_width: f32,
}

/// A slider's row of boxes across its window, in the layout's pixels, as
/// `W3DGadgetHorizontalSliderImageDraw` lays it: each box `size` wide and high and `pitch` from
/// the last, the first at `offset`, which centers the row; and the width it fills its boxes
/// over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SliderRow {
    pub(crate) count: u16,
    pub(crate) size: u16,
    pub(crate) pitch: u16,
    pub(crate) offset: i32,
    pub(crate) width: u16,
}

impl DrawnSlider {
    /// Spawns the parts of `slider` in the window `window` of `rect`, which starts at its least
    /// value, and makes it a slider that sets its own value.
    pub(crate) fn spawn(
        commands: &mut Commands<'_, '_>,
        slider: &Slider,
        rect: PixelRect,
        window: Entity,
        sources: LayoutSources<'_>,
    ) -> Self {
        let boxes = &slider.boxes;
        let [box_left, _, box_right, _] = boxes.filled.rect.edges();
        let [left, top, right, bottom] = rect.edges();
        let row = SliderRow::of(right - left, box_right - box_left, boxes.gap);
        let [width, height] = [right - left, bottom - top].map(f32::from);
        let percent = |length: f32, of: f32| Val::Percent(length / of * 100.0);
        let square = |left: f32, top: f32, size: f32| Node {
            position_type: PositionType::Absolute,
            left: percent(left, width),
            top: percent(top, height),
            width: percent(size, width),
            height: percent(size, height),
            ..Node::default()
        };
        let filled = sources.image(&boxes.filled, NodeImageMode::Stretch);
        let empty = sources.image(&boxes.empty, NodeImageMode::Stretch);
        let hilite = boxes.hilite.as_ref().map(|hilite| {
            let row_node = Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..Node::default()
            };
            let parent = commands
                .spawn((row_node, Visibility::Hidden, ChildOf(window)))
                .id();
            let image = sources.image(hilite, NodeImageMode::Stretch);
            let size = f32::from(row.pitch);
            let top = f32::from(row.size / 3);
            for at in 0..=row.count {
                let left =
                    row.offset - i32::from(row.pitch / 2) + i32::from(at) * i32::from(row.pitch);
                commands.spawn((
                    square(left as f32, top, size),
                    image.clone(),
                    ChildOf(parent),
                ));
            }
            parent
        });
        let size = f32::from(row.size);
        let boxes = (0..row.count)
            .map(|at| {
                let left = row.offset + i32::from(at) * i32::from(row.pitch);
                let node = square(left as f32, 0.0, size);
                commands.spawn((node, empty.clone(), ChildOf(window))).id()
            })
            .collect();
        let [thumb_width, thumb_height] = slider.thumb.map(|edge| f32::from(edge.get()));
        let thumb_node = Node {
            position_type: PositionType::Absolute,
            width: percent(thumb_width, width),
            height: percent(thumb_height, height),
            ..Node::default()
        };
        let thumb = commands
            .spawn((thumb_node, SliderThumb, ChildOf(window)))
            .id();
        let [least, most] = [slider.least, slider.most].map(|value| value as f32);
        commands
            .entity(window)
            .insert((
                SliderWidget {
                    track_click: TrackClick::Step,
                    orientation: SliderOrientation::Horizontal,
                },
                SliderRange::new(least, most),
                SliderValue(least),
                SliderStep((most - least) * f32::from(slider.page_percent) / 100.0),
                SliderPrecision(0),
            ))
            .observe(slider_self_update);
        Self {
            row,
            least: slider.least,
            most: slider.most,
            boxes,
            filled,
            empty,
            hilite,
            thumb,
            thumb_width: thumb_width / width,
        }
    }

    /// Fills each slider's boxes up to its value and places its thumb there, as it spawns and as
    /// its value changes.
    pub(crate) fn fill(
        sliders: Query<'_, '_, (&Self, &SliderValue), Changed<SliderValue>>,
        mut images: Query<'_, '_, &mut ImageNode>,
        mut nodes: Query<'_, '_, &mut Node>,
    ) {
        for (slider, value) in &sliders {
            let value = value.0.round() as i32;
            let filled = slider.row.filled(value, slider.least, slider.most);
            for (at, &entity) in slider.boxes.iter().enumerate() {
                let image = if at < filled {
                    &slider.filled
                } else {
                    &slider.empty
                };
                let mut shown = images.get_mut(entity).expect("a slider's box is an image");
                if shown.image != image.image || shown.rect != image.rect {
                    *shown = image.clone();
                }
            }
            let share = (value - slider.least) as f32 / (slider.most - slider.least) as f32;
            let mut thumb = nodes
                .get_mut(slider.thumb)
                .expect("a slider's thumb is a node");
            thumb.left = Val::Percent(share * (1.0 - slider.thumb_width) * 100.0);
        }
    }

    /// Shows its highlight's boxes when `shown`.
    pub(crate) fn show_hilite(
        &self,
        shown: bool,
        visibilities: &mut Query<'_, '_, &mut Visibility>,
    ) {
        if let Some(hilite) = self.hilite {
            let mut visibility = visibilities
                .get_mut(hilite)
                .expect("a slider's row is a node");
            visibility.set_if_neq(if shown {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            });
        }
    }
}

impl SliderRow {
    /// The row of boxes `size` wide and `gap` apart across a slider `width` wide: as many as
    /// fit with each box's right edge short of the width, centered by half what the box after
    /// the last leaves of it.
    pub(crate) fn of(width: u16, size: u16, gap: u16) -> Self {
        assert!(size > 0, "a slider's box is wider than nothing");
        let pitch = size + gap;
        let mut count = 0;
        let mut end = i32::from(size);
        while end < i32::from(width) {
            end += i32::from(pitch);
            count += 1;
        }
        let covered = end - i32::from(size);
        Self {
            count,
            size,
            pitch,
            offset: (i32::from(width) - covered) / 2,
            width,
        }
    }

    /// How many of its boxes `value` fills, of a slider from `least` to `most`: those that start
    /// at or before the value's share of the width, as the original counts them from the
    /// window's left edge, none at the least value.
    pub(crate) fn filled(self, value: i32, least: i32, most: i32) -> usize {
        if value == least {
            return 0;
        }
        // In single precision, truncated toward zero, as the original's `Real` and `REAL_TO_INT`.
        let share = (value - least) as f32 / (most - least) as f32;
        let reach = (share * f32::from(self.width)) as i32;
        (0..self.count)
            .take_while(|&at| i32::from(at) * i32::from(self.pitch) <= reach)
            .count()
    }
}

#[cfg(test)]
mod tests {
    use crate::window_layouts::drawn_slider::SliderRow;

    #[test]
    fn a_sliders_row_centers_the_boxes_that_fit_and_fills_them_to_its_value() {
        // Boxes of 6 with a gap of 2 across 90, the game speed's width: a box ends at 6, then
        // 14, ... 86, 94; the loop counts the 11 boxes whose end it passed below 90, its last
        // end, 94, less a box, 88, covered, so the row starts (90 - 88) / 2 = 1 in.
        let row = SliderRow::of(90, 6, 2);
        assert_eq!(
            row,
            SliderRow {
                count: 11,
                size: 6,
                pitch: 8,
                offset: 1,
                width: 90,
            }
        );
        // From 15 to 61: the least fills none; 16 reaches 90 / 46 = 1.95, floored 1, past the
        // first box's start, 0; 38 reaches 45, past the starts 0, 8, ... 40, six; the most
        // reaches 90, past all 11 starts up to 80.
        assert_eq!(row.filled(15, 15, 61), 0);
        assert_eq!(row.filled(16, 15, 61), 1);
        assert_eq!(row.filled(38, 15, 61), 6);
        assert_eq!(row.filled(61, 15, 61), 11);
        // A window narrower than a box holds none.
        assert_eq!(SliderRow::of(5, 6, 2).count, 0);
        // A wider gap fits fewer: ends 6, 16, ..., 86, 96: nine below 90, covered 90, offset 0.
        let wide = SliderRow::of(90, 6, 4);
        assert_eq!([wide.count, wide.pitch], [9, 10]);
        assert_eq!(wide.offset, 0);
    }
}
