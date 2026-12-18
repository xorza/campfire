use bevy::ecs::entity::Entity;
use bevy::ecs::message::MessageReader;
use bevy::ecs::observer::On;
use bevy::ecs::query::{Added, Has, With};
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input_focus::InputFocus;
use bevy::picking::events::PointerClick;
use bevy::picking::pointer::PointerButton;
use bevy::text::{EditableText, TextEdit};
use bevy::ui::InteractionDisabled;

use crate::shell::lobby_binding::{LobbyBinding, LobbyControl};
use crate::shell::lobby_screen::{LobbyRoot, LobbyState};
use crate::shell::shell_settings::ShellSettings;
use crate::window_layouts::drawn_layout::DrawnLayout;
use crate::window_layouts::drawn_window::DrawnWindow;

/// The lobby's entry of the player's name: the entity of its text, and whether it held the focus
/// at the last frame, so a loss of it takes the name (02-engine-core.md, The name is a setting).
#[derive(Resource, Debug)]
pub(crate) struct NameEntry {
    pub(super) text: Entity,
    held: bool,
}

impl NameEntry {
    /// Finds the entry of a lobby that binds one as its layout spawns, and shows the player's
    /// name in it.
    pub(super) fn home(
        layouts: Query<'_, '_, &DrawnLayout, (Added<DrawnLayout>, With<LobbyRoot>)>,
        binding: Res<'_, LobbyBinding>,
        state: Res<'_, LobbyState>,
        settings: Res<'_, ShellSettings>,
        windows: Query<'_, '_, &DrawnWindow>,
        mut entries: Query<'_, '_, &mut EditableText>,
        mut commands: Commands<'_, '_>,
    ) {
        let Some(place) = binding.window(LobbyControl::Name) else {
            return;
        };
        for layout in &layouts {
            let window = windows
                .get(layout.window(place))
                .expect("a layout's window is drawn");
            let text = window.text().expect("an entry field has a text").entity;
            let mut entry = entries.get_mut(text).expect("an entry field is editable");
            Self::show(&mut entry, state.name(&settings.file).as_str());
            commands.insert_resource(Self { text, held: false });
        }
    }

    /// Takes the entry's text as the player's name as it loses the focus or takes Enter, which
    /// then leaves it, and shows it trimmed, as Zero Hour's lobby puts it back; or the name kept,
    /// of a text refused.
    pub(super) fn take(
        mut typed: MessageReader<'_, '_, KeyboardInput>,
        mut focus: ResMut<'_, InputFocus>,
        mut name: ResMut<'_, Self>,
        mut state: ResMut<'_, LobbyState>,
        mut settings: ResMut<'_, ShellSettings>,
        mut entries: Query<'_, '_, &mut EditableText>,
    ) {
        let holds = focus.get() == Some(name.text);
        let entered = (typed.read())
            .filter(|key| holds && key.state.is_pressed() && key.logical_key == Key::Enter)
            .count()
            > 0;
        if entered {
            focus.clear();
        }
        let left = name.held && !holds;
        name.held = holds && !entered;
        if !entered && !left {
            return;
        }
        let mut entry = entries
            .get_mut(name.text)
            .expect("an entry field is editable");
        let text = entry.value().to_string();
        if state.take_name(&text, &mut settings) {
            Self::show(&mut entry, text.trim());
        } else {
            Self::show(&mut entry, state.name(&settings.file).as_str());
        }
    }

    /// Empties the entry as its clear is clicked, which takes the name of the player's key, as
    /// Zero Hour's Clear does.
    pub(super) fn clear(
        click: On<'_, '_, PointerClick>,
        controls: Query<'_, '_, (&LobbyControl, Has<InteractionDisabled>)>,
        name: Res<'_, Self>,
        mut state: ResMut<'_, LobbyState>,
        mut settings: ResMut<'_, ShellSettings>,
        mut entries: Query<'_, '_, &mut EditableText>,
    ) {
        let cleared = controls.get(click.entity) == Ok((&LobbyControl::ClearName, false));
        if click.button != PointerButton::Primary || !cleared {
            return;
        }
        state.take_name("", &mut settings);
        let mut entry = entries
            .get_mut(name.text)
            .expect("an entry field is editable");
        Self::show(&mut entry, "");
    }

    /// Replaces the entry's text with `text`, its cursor at the end.
    fn show(entry: &mut EditableText, text: &str) {
        entry.clear();
        entry.editor_mut().set_text(text);
        entry.queue_edit(TextEdit::TextEnd(false));
    }
}
