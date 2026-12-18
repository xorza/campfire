use bevy::camera::visibility::Visibility;
use bevy::color::Color;
use bevy::ecs::change_detection::DetectChangesMut;
use bevy::ecs::entity::Entity;
use bevy::ecs::system::{Query, SystemParam};
use bevy::ui::widget::Text;

use crate::window_layouts::drawn_window::DrawnWindow;

/// What a screen writes into its layout's text windows, as a row of players: their windows, their
/// texts, and whether they show.
#[derive(SystemParam)]
pub(crate) struct WindowLines<'w, 's> {
    pub(crate) windows: Query<'w, 's, &'static mut DrawnWindow>,
    lines: Query<'w, 's, &'static mut Text>,
    shown: Query<'w, 's, &'static mut Visibility>,
}

impl WindowLines<'_, '_> {
    /// Shows the window `window` with the line `line`, in `color`.
    pub(crate) fn write(&mut self, window: Entity, line: &str, color: Color) {
        if let Ok(mut drawn) = self.windows.get_mut(window) {
            drawn.color_text(color);
            if let Some(text) = drawn.text()
                && let Ok(mut shown) = self.lines.get_mut(text.entity)
                && shown.0 != line
            {
                line.clone_into(&mut shown.0);
            }
        }
        self.show(window, Visibility::Inherited);
    }

    /// Sets whether the window `window` shows.
    pub(crate) fn show(&mut self, window: Entity, visibility: Visibility) {
        if let Ok(mut shown) = self.shown.get_mut(window) {
            shown.set_if_neq(visibility);
        }
    }
}
