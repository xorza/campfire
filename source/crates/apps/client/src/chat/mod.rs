use std::collections::VecDeque;
use std::num::NonZeroUsize;
use std::time::Duration;

use bevy::app::{App, Plugin, Startup, Update};
use bevy::asset::AssetServer;
use bevy::camera::visibility::Visibility;
use bevy::color::{Alpha, Color};
use bevy::ecs::change_detection::DetectChangesMut;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::message::MessageReader;
use bevy::ecs::query::With;
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::schedule::common_conditions::resource_exists;
use bevy::ecs::system::{Commands, Local, Query, Res, ResMut};
use bevy::input::ButtonInput;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::math::Vec2;
use bevy::picking::Pickable;
use bevy::text::{EditableText, TextColor, TextFont};
use bevy::time::{Real, Time};
use bevy::ui::widget::{Text, TextShadow};
use bevy::ui::{FlexDirection, Node, PositionType, Val};
use campfire_client_files::MessageLines;
use campfire_common::ErrorReport;
use campfire_host::{ChatHeard, ChatSay, ChatTo, JoinState};
use campfire_protocol::{ChatText, TrimmedTextError};
use campfire_session::ClientChat;
use tracing::warn;

use crate::client_packages::ClientPackages;
use crate::engine_text::{EngineArg, EngineMessage, EngineText};
use crate::input_map::{Act, InputMap};
use crate::ui_style::set_text;
use crate::view::client_data::MatchChat;
use crate::view::match_colors::MatchColors;
use crate::view::match_hud::MatchHud;
use crate::view::view_systems::ViewSystems;
use crate::view::wearer::Wearer;
use crate::window_layouts::drawn_layout::DrawnLayout;
use crate::window_layouts::drawn_window::DrawnWindow;
use crate::window_layouts::layout_sources::LayoutSources;

/// The chat (08-sessions.md, Chat): the entry where the own player writes a line, which its
/// chords open to everyone or to its allies, Enter sends and Escape closes, keeping the line;
/// and the lines its server passed on, each in its speaker's color, as the HUD's messages show.
#[derive(Debug)]
pub(crate) struct ChatPlugin;

/// The entry laid, hidden until a chord opens it: its root, the text of its entry field and of
/// its label, the label's text for each whom a line is to, and whom the line written is to while
/// it is open.
#[derive(Resource, Debug)]
struct ChatBox {
    root: Entity,
    entry: Entity,
    label: Entity,
    everyone: String,
    allies: String,
    open: Option<ChatTo>,
}

/// The entry's layout spawned, its windows not yet: its root.
#[derive(Resource, Debug)]
struct ChatLaid {
    root: Entity,
}

/// The lines the HUD shows: their look, the column's lines from the top, and the lines heard and
/// not yet faded out, the oldest first, at most as many as the column's.
#[derive(Resource, Debug)]
struct ChatLines {
    look: MessageLines,
    lines: Box<[Entity]>,
    heard: VecDeque<HeardLine>,
}

/// A line heard: what it shows, its speaker's color, and when it came, by the real clock.
#[derive(Debug)]
struct HeardLine {
    text: String,
    color: Color,
    came: Duration,
}

/// How far a line's shadow falls from it, in logical pixels, as Zero Hour's `DisplayString`
/// draws its drop shadow one pixel right and down.
const SHADOW: Vec2 = Vec2::ONE;

impl Plugin for ChatPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, (Self::lay, Self::home).chain());
        app.add_systems(
            Update,
            (
                Self::write.run_if(resource_exists::<ChatBox>),
                Self::show.run_if(resource_exists::<ChatLines>),
            )
                .after(ViewSystems),
        );
    }
}

impl ChatPlugin {
    /// Spawns the entry's layout hidden, its root passing the pointer, as its windows take it,
    /// and the column of the HUD's lines at its place, each line hidden.
    fn lay(
        (chat, hud): (Res<'_, MatchChat>, Res<'_, MatchHud>),
        (assets, packages): (Res<'_, AssetServer>, Res<'_, ClientPackages>),
        mut commands: Commands<'_, '_>,
    ) {
        if let Some(binding) = &chat.0 {
            let sources = LayoutSources::of(&packages, &assets);
            let root = DrawnLayout::spawn(&mut commands, &binding.layout, sources);
            commands
                .entity(root)
                .insert((Visibility::Hidden, Pickable::IGNORE));
            commands.insert_resource(ChatLaid { root });
        }
        if let Some(look) = hud.0.messages {
            let [left, top] = look.at.map(|edge| Val::Px(f32::from(edge)));
            let column = Node {
                position_type: PositionType::Absolute,
                left,
                top,
                flex_direction: FlexDirection::Column,
                ..Node::default()
            };
            let column = commands.spawn((column, Pickable::IGNORE)).id();
            let size = f32::from(look.points.get()) * 96.0 / 72.0;
            let lines = (0..look.most.get())
                .map(|_| {
                    let line = (
                        Text::default(),
                        TextFont::from_font_size(size),
                        TextColor::default(),
                        TextShadow {
                            offset: SHADOW,
                            color: Color::BLACK,
                        },
                        Visibility::Hidden,
                        Pickable::IGNORE,
                        ChildOf(column),
                    );
                    commands.spawn(line).id()
                })
                .collect();
            commands.insert_resource(ChatLines {
                look,
                lines,
                heard: VecDeque::with_capacity(NonZeroUsize::from(look.most).get()),
            });
        }
    }

    /// Finds the entry's windows, its layout now spawned, and its label's texts.
    fn home(
        laid: Option<Res<'_, ChatLaid>>,
        chat: Res<'_, MatchChat>,
        (assets, packages): (Res<'_, AssetServer>, Res<'_, ClientPackages>),
        layouts: Query<'_, '_, &DrawnLayout>,
        windows: Query<'_, '_, &DrawnWindow>,
        mut commands: Commands<'_, '_>,
    ) {
        let Some(laid) = laid else {
            return;
        };
        let binding = chat.0.as_ref().expect("a laid chat is bound");
        let drawn = layouts.get(laid.root).expect("a laid chat is drawn");
        let text = |place: usize| {
            let window = windows
                .get(drawn.window(place))
                .expect("a layout's window is drawn");
            window
                .text()
                .expect("a bound chat's window has a text")
                .entity
        };
        let sources = LayoutSources::of(&packages, &assets);
        commands.insert_resource(ChatBox {
            root: laid.root,
            entry: text(binding.entry),
            label: text(binding.label),
            everyone: sources.text(&binding.everyone),
            allies: sources.text(&binding.allies),
            open: None,
        });
        commands.remove_resource::<ChatLaid>();
    }

    /// Opens the entry on a chord, to whom its act's line is, while the own player plays a slot,
    /// its label saying so and the entry taking the focus; sends its line on Enter, of none but
    /// a line of chat, and closes it, emptied; and closes it, keeping the line, once it loses the
    /// focus, as Escape takes it.
    #[expect(
        clippy::too_many_arguments,
        reason = "a system takes each query and resource it reads as its own parameter"
    )]
    fn write(
        (input, keys, join): (
            Res<'_, InputMap>,
            Res<'_, ButtonInput<KeyCode>>,
            Res<'_, JoinState>,
        ),
        mut typed: MessageReader<'_, '_, KeyboardInput>,
        mut focus: ResMut<'_, InputFocus>,
        mut chat_box: ResMut<'_, ChatBox>,
        mut chat: ResMut<'_, ClientChat>,
        mut entries: Query<'_, '_, &mut EditableText>,
        mut texts: Query<'_, '_, &mut Text>,
        mut shown: Query<'_, '_, &mut Visibility>,
    ) {
        let mut entered = false;
        for key in typed.read() {
            entered |= key.state.is_pressed() && key.logical_key == Key::Enter;
        }
        let root = chat_box.root;
        let mut show = |visible| {
            if let Ok(mut visibility) = shown.get_mut(root) {
                visibility.set_if_neq(visible);
            }
        };
        let Some(to) = chat_box.open else {
            let acts = [
                (Act::ChatEveryone, ChatTo::Everyone),
                (Act::ChatAllies, ChatTo::Allies),
            ];
            let opened = acts.into_iter().find(|&(act, _)| input.pressed(act, &keys));
            if let Some((_, to)) = opened
                && join.player_slot().is_some()
            {
                let label = match to {
                    ChatTo::Everyone => &chat_box.everyone,
                    ChatTo::Allies => &chat_box.allies,
                };
                set_text(&mut texts, chat_box.label, label);
                show(Visibility::Inherited);
                focus.set(chat_box.entry, FocusCause::Navigated);
                chat_box.open = Some(to);
            }
            return;
        };
        if focus.get() != Some(chat_box.entry) {
            show(Visibility::Hidden);
            chat_box.open = None;
            return;
        }
        if !entered {
            return;
        }
        let mut entry = entries
            .get_mut(chat_box.entry)
            .expect("a chat's entry is an entry field");
        let line = entry.value().to_string();
        entry.clear();
        match ChatText::new(&line) {
            Ok(text) => chat.say(ChatSay { to, text }),
            Err(TrimmedTextError::Empty) => {}
            Err(problem) => {
                warn!(error = %ErrorReport::of(&problem), "a line of chat is not sent");
            }
        }
        show(Visibility::Hidden);
        focus.clear();
        chat_box.open = None;
    }

    /// Takes the lines heard, `heard` its scratch, each its speaker's name and its text in its
    /// speaker's color, the oldest dropped past the column's lines; drops those faded out; and
    /// writes the rest into the column, the newest last, each fading over the look's fade once
    /// its life passed, and hides the lines left over.
    fn show(
        (time, engine, colors): (
            Res<'_, Time<Real>>,
            Res<'_, EngineText>,
            Res<'_, MatchColors>,
        ),
        mut chat: ResMut<'_, ClientChat>,
        mut lines: ResMut<'_, ChatLines>,
        mut heard: Local<'_, Vec<ChatHeard>>,
        mut name: Local<'_, String>,
        mut texts: Query<'_, '_, &mut Text>,
        mut looks: Query<'_, '_, (&mut TextColor, &mut TextShadow, &mut Visibility), With<Text>>,
    ) {
        let now = time.elapsed();
        chat.take_heard(&mut heard);
        let lines = &mut *lines;
        let most = lines.lines.len();
        for said in heard.drain(..) {
            name.clear();
            let number = [("number", EngineArg::Count(u64::from(said.from.get()) + 1))];
            engine.write(EngineMessage::PlayerName, &number, &mut name);
            let args = [
                ("name", EngineArg::Text(&name)),
                ("text", EngineArg::Text(said.text.as_str())),
            ];
            let mut text = String::new();
            engine.write(EngineMessage::ChatLine, &args, &mut text);
            if lines.heard.len() == most {
                lines.heard.pop_front();
            }
            lines.heard.push_back(HeardLine {
                text,
                color: colors.color(Wearer::Player(said.from)),
                came: now,
            });
        }
        let look = lines.look;
        while lines
            .heard
            .front()
            .is_some_and(|line| line.alpha(now, look).is_none())
        {
            lines.heard.pop_front();
        }
        for (at, &entity) in lines.lines.iter().enumerate() {
            let shown = lines.heard.get(at);
            if let Some(line) = shown {
                set_text(&mut texts, entity, &line.text);
            }
            let Ok((mut color, mut shadow, mut visibility)) = looks.get_mut(entity) else {
                continue;
            };
            let Some(line) = shown else {
                visibility.set_if_neq(Visibility::Hidden);
                continue;
            };
            let alpha = line.alpha(now, look).expect("a line faded out is dropped");
            color.set_if_neq(TextColor(line.color.with_alpha(alpha)));
            let dark = Color::BLACK.with_alpha(alpha);
            if shadow.color != dark {
                shadow.color = dark;
            }
            visibility.set_if_neq(Visibility::Inherited);
        }
    }
}

impl HeardLine {
    /// Its opacity at `now` by `look`: whole through its life, then falling evenly to none over
    /// its fade; none once faded out.
    fn alpha(&self, now: Duration, look: MessageLines) -> Option<f32> {
        let age = now.saturating_sub(self.came);
        let life = Duration::from_millis(u64::from(look.life_ms));
        let fade = Duration::from_millis(u64::from(look.fade_ms));
        let Some(fading) = age.checked_sub(life) else {
            return Some(1.0);
        };
        (fading < fade).then(|| 1.0 - fading.as_secs_f32() / fade.as_secs_f32())
    }
}

#[cfg(test)]
mod tests;
