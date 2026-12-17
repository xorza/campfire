use std::fmt::Write as _;
use std::num::NonZeroU64;

use bevy::app::{App, Plugin, Startup, Update};
use bevy::camera::visibility::Visibility;
use bevy::ecs::change_detection::DetectChangesMut;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::query::{Allow, With};
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::system::{Commands, Local, Query, Res, ResMut};
use bevy::text::{FontWeight, TextColor, TextFont};
use bevy::ui::widget::Text;
use bevy::ui::{AlignItems, FlexDirection, Node, PositionType, Val};
use campfire_actions::{ActionBook, PublicTimer, PublicTimers};
use campfire_common::{PlayerSlot, Tick, Ticks};
use campfire_players::Player;
use campfire_sim::{MatchRate, SimTick, Unpredicted};
use campfire_values::ActionId;

use crate::name_texts::NameTexts;
use crate::ui_style::font;
use crate::view::match_colors::MatchColors;
use crate::view::view_systems::ViewSystems;
use crate::view::wearer::Wearer;

/// Every player's public cooldowns at the window's top right, one line each, the action's name
/// and the whole minutes and seconds left, in its player's color, bold and flashing every
/// 500 ms once ready, as `InGameUI::draw` draws Zero Hour's superweapon timers, a cooldown its
/// player keeps once, of its first unit, as `InGameUI::draw` draws a shared power's first timer
/// alone (04-capabilities/actions.md, A cooldown may be public).
#[derive(Debug)]
pub(crate) struct PublicTimersPlugin;

/// The column of the lines, and the lines it holds, in their order, each spawned as the most
/// shown at once grows.
#[derive(Resource, Debug)]
struct TimerLines {
    column: Entity,
    lines: Vec<Entity>,
}

/// On a line of the column.
#[derive(Component, Debug)]
struct TimerLine;

/// How a timer's line reads at a tick: its seconds left, rounded up, and whether it shows, as a
/// ready timer flashes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct TimerLook {
    seconds: u64,
    ready: bool,
    shown: bool,
}

/// How far the column stands in from the window's top and right edges, in pixels.
const INSET: f32 = 12.0;

/// The half period of a ready timer's flash, in milliseconds, as `InGameUI` turns its line on
/// and off.
const FLASH_MS: u64 = 500;

impl Plugin for PublicTimersPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, Self::spawn);
        app.add_systems(Update, Self::show.after(ViewSystems));
    }
}

impl PublicTimersPlugin {
    /// Spawns the column, empty, at the window's top right.
    fn spawn(mut commands: Commands<'_, '_>) {
        let column = Node {
            position_type: PositionType::Absolute,
            top: Val::Px(INSET),
            right: Val::Px(INSET),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::FlexEnd,
            ..Node::default()
        };
        let column = commands.spawn(column).id();
        commands.insert_resource(TimerLines {
            column,
            lines: Vec::new(),
        });
    }

    /// Writes each player's timers, in the order of their player slots and then of their units
    /// and slots, into the lines, but each of a cooldown its player keeps after the first under
    /// the same action, `kept` its scratch, and hides the lines left over. A client knows the
    /// players by their entities, as the server sends them, the mode's teams being the server's
    /// alone.
    #[expect(
        clippy::too_many_arguments,
        reason = "a system takes each query and resource it reads as its own parameter"
    )]
    fn show(
        (tick, rate): (Res<'_, SimTick>, Res<'_, MatchRate>),
        (names, colors, book): (
            Res<'_, NameTexts<ActionId>>,
            Res<'_, MatchColors>,
            Res<'_, ActionBook>,
        ),
        players: Query<'_, '_, (Entity, &Player, &PublicTimers), Allow<Unpredicted>>,
        mut order: Local<'_, Vec<(PlayerSlot, Entity)>>,
        mut lines: ResMut<'_, TimerLines>,
        mut texts: Query<
            '_,
            '_,
            (&mut Text, &mut TextColor, &mut TextFont, &mut Visibility),
            With<TimerLine>,
        >,
        (mut line, mut kept): (Local<'_, String>, Local<'_, Vec<ActionId>>),
        mut commands: Commands<'_, '_>,
    ) {
        order.clear();
        order.extend((players.iter()).map(|(entity, player, ..)| (player.player_slot(), entity)));
        order.sort_unstable_by_key(|&(player_slot, ..)| player_slot);
        let now = tick.start();
        let hz = NonZeroU64::from(rate.hz());
        let mut at = 0;
        for &(player_slot, player) in &*order {
            let (.., timers) = players.get(player).expect("a player the frame listed");
            let color = colors.color(Wearer::Player(player_slot));
            kept.clear();
            for timer in timers.iter() {
                let shared = book
                    .get(timer.action)
                    .and_then(|action| action.cooldown.kept());
                if let Some(shared) = shared {
                    if kept.contains(&shared) {
                        continue;
                    }
                    kept.push(shared);
                }
                let look = TimerLook::of(timer, now, hz);
                line.clear();
                look.write(names.of(timer.action), &mut line);
                if at == lines.lines.len() {
                    let column = lines.column;
                    let line = (TimerLine, Text::default(), font(), TextColor(color));
                    lines
                        .lines
                        .push(commands.spawn((line, ChildOf(column))).id());
                }
                let entity = lines.lines[at];
                at += 1;
                // A line spawned this frame comes with the commands, and shows from the next.
                let Ok((mut text, mut shown_color, mut text_font, mut visibility)) =
                    texts.get_mut(entity)
                else {
                    continue;
                };
                if text.0 != *line {
                    line.clone_into(&mut text.0);
                }
                shown_color.set_if_neq(TextColor(color));
                let weight = if look.ready {
                    FontWeight::BOLD
                } else {
                    FontWeight::NORMAL
                };
                if text_font.weight != weight {
                    text_font.weight = weight;
                }
                let visible = if look.shown {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
                visibility.set_if_neq(visible);
            }
        }
        for &left in &lines.lines[at..] {
            if let Ok((.., mut visibility)) = texts.get_mut(left) {
                visibility.set_if_neq(Visibility::Hidden);
            }
        }
    }
}

impl TimerLook {
    /// How `timer` reads at `now`, at `hz` ticks a second.
    fn of(timer: &PublicTimer, now: Tick, hz: NonZeroU64) -> Self {
        let left = timer.ready_by(now).since(now).map_or(0, Ticks::get);
        let ready = left == 0;
        let flash = (now.get() * 1000 / hz / FLASH_MS).is_multiple_of(2);
        Self {
            seconds: left.div_ceil(hz.get()),
            ready,
            shown: !ready || flash,
        }
    }

    /// Writes its line of the action `name` into `line`: the name and its whole minutes and
    /// seconds left.
    fn write(self, name: &str, line: &mut String) {
        let (minutes, seconds) = (self.seconds / 60, self.seconds % 60);
        write!(line, "{name}: {minutes}:{seconds:02}").expect("a String takes any text");
    }
}

#[cfg(test)]
mod tests;
