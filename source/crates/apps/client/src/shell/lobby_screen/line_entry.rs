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
use bevy::text::EditableText;
use bevy::time::{Real, Time};
use bevy::ui::InteractionDisabled;

use crate::shell::lobby_binding::{LobbyBinding, LobbyControl};
use crate::shell::lobby_screen::{LobbyRoot, LobbyState};
use crate::window_layouts::drawn_layout::DrawnLayout;
use crate::window_layouts::drawn_window::DrawnWindow;

/// The lobby's entry of the player's line of chat: the entity of its text, which Enter or the
/// chat's button says (05-protocol-spec.md, A line of chat is an ephemeral event).
#[derive(Resource, Debug)]
pub(crate) struct LineEntry {
    pub(super) text: Entity,
}

impl LineEntry {
    /// Finds the entry of a lobby that binds one as its layout spawns.
    pub(super) fn home(
        layouts: Query<'_, '_, &DrawnLayout, (Added<DrawnLayout>, With<LobbyRoot>)>,
        binding: Res<'_, LobbyBinding>,
        windows: Query<'_, '_, &DrawnWindow>,
        mut commands: Commands<'_, '_>,
    ) {
        let Some(place) = binding.window(LobbyControl::Line) else {
            return;
        };
        for layout in &layouts {
            let window = windows
                .get(layout.window(place))
                .expect("a layout's window is drawn");
            let text = window.text().expect("an entry field has a text").entity;
            commands.insert_resource(Self { text });
        }
    }

    /// Says the entry's line as it takes Enter, which leaves it the focus, as Zero Hour's lobby
    /// keeps its chat's entry.
    pub(super) fn enter(
        mut typed: MessageReader<'_, '_, KeyboardInput>,
        focus: Res<'_, InputFocus>,
        line: Res<'_, Self>,
        mut state: ResMut<'_, LobbyState>,
        time: Res<'_, Time<Real>>,
        mut entries: Query<'_, '_, &mut EditableText>,
    ) {
        let holds = focus.get() == Some(line.text);
        let entered = (typed.read())
            .filter(|key| holds && key.state.is_pressed() && key.logical_key == Key::Enter)
            .count()
            > 0;
        if entered {
            line.say(&mut state, &time, &mut entries);
        }
    }

    /// Says the entry's line as the chat's button is clicked.
    pub(super) fn click(
        click: On<'_, '_, PointerClick>,
        controls: Query<'_, '_, (&LobbyControl, Has<InteractionDisabled>)>,
        line: Res<'_, Self>,
        mut state: ResMut<'_, LobbyState>,
        time: Res<'_, Time<Real>>,
        mut entries: Query<'_, '_, &mut EditableText>,
    ) {
        let said = controls.get(click.entity) == Ok((&LobbyControl::Say, false));
        if click.button == PointerButton::Primary && said {
            line.say(&mut state, &time, &mut entries);
        }
    }

    /// Says the entry's text, which empties it once the lobby takes it.
    fn say(
        &self,
        state: &mut LobbyState,
        time: &Time<Real>,
        entries: &mut Query<'_, '_, &mut EditableText>,
    ) {
        let mut entry = entries
            .get_mut(self.text)
            .expect("an entry field is editable");
        let text = entry.value().to_string();
        if state.say(&text, time.elapsed()) {
            entry.clear();
        }
    }
}
