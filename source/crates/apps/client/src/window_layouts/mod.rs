use bevy::app::{App, Plugin, PostUpdate, PreUpdate};
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::input::InputSystems;
use bevy::input_focus::InputFocus;
use bevy::ui::UiSystems;

use crate::window_layouts::drawn_layout::DrawnLayout;
use crate::window_layouts::drawn_list::{DrawnList, DrawnRow};
use crate::window_layouts::drawn_part::DrawnPart;
use crate::window_layouts::drawn_slider::DrawnSlider;
use crate::window_layouts::drawn_window::DrawnWindow;
use crate::window_layouts::layout_radio::LayoutRadio;

pub(crate) mod drawn_layout;
pub(crate) mod drawn_list;
mod drawn_part;
pub(crate) mod drawn_slider;
pub(crate) mod drawn_window;
pub(crate) mod layout_fit;
mod layout_radio;
pub(crate) mod layout_sources;
pub(crate) mod list_rows;
pub(crate) mod row_chosen;
pub(crate) mod row_taken;
pub(crate) mod window_lines;
mod window_parts;
mod window_skins;
pub(crate) mod window_state;

/// The window layouts the client draws: each fit to the window by one factor and centered, as it
/// spawns and as the window changes (02-engine-core.md, A layout keeps its shape), and each window
/// drawn in its state, a button or a widget highlighted under the pointer (02-engine-core.md, What
/// a window draws), each widget Bevy's, which its own plugins, of Bevy's defaults, run
/// (02-engine-core.md, Widgets are Bevy's), an entry field holding the keys while it holds the
/// focus.
#[derive(Debug)]
pub(crate) struct WindowLayoutsPlugin;

impl Plugin for WindowLayoutsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<InputFocus>();
        app.add_systems(PreUpdate, DrawnWindow::hold_keys.after(InputSystems));
        app.add_systems(
            PostUpdate,
            (
                DrawnList::fill,
                (
                    DrawnLayout::fit,
                    DrawnWindow::show,
                    DrawnSlider::fill,
                    DrawnList::follow,
                    DrawnList::show_selected,
                    DrawnWindow::show_choice,
                    DrawnPart::show,
                ),
            )
                .chain()
                .before(UiSystems::Prepare),
        );
        app.add_observer(DrawnWindow::recheck);
        app.add_observer(DrawnWindow::uncheck);
        app.add_observer(LayoutRadio::check);
        app.add_observer(DrawnList::disable);
        app.add_observer(DrawnList::enable);
        app.add_observer(DrawnRow::select);
        app.add_observer(DrawnRow::deselect);
        app.add_observer(DrawnRow::take);
        app.add_observer(DrawnList::chosen);
        app.add_observer(DrawnList::rechosen);
        app.add_observer(DrawnList::close_off);
    }
}

#[cfg(test)]
mod tests;
