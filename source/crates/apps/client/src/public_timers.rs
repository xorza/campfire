use std::fmt::Write as _;
use std::num::NonZeroU64;

use bevy::app::{App, Plugin, Startup, Update};
use bevy::camera::visibility::Visibility;
use bevy::color::Color;
use bevy::ecs::change_detection::DetectChangesMut;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::query::With;
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::system::{Commands, Local, Query, Res, ResMut};
use bevy::text::{FontWeight, TextColor, TextFont};
use bevy::ui::widget::Text;
use bevy::ui::{AlignItems, FlexDirection, Node, PositionType, Val};
use campfire_actions::{PublicTimer, PublicTimers};
use campfire_common::{PlayerSlot, Tick, Ticks};
use campfire_names::MatchNames;
use campfire_players::PlayerRows;
use campfire_sim::{MatchRate, SimTick};
use campfire_values::ActionId;

use crate::name_texts::NameTexts;
use crate::ui_style::font;
use crate::view::match_colors::MatchColors;
use crate::view::view_systems::ViewSystems;

/// Every player's public cooldowns at the window's top right, one line each, the action's name
/// and the whole minutes and seconds left, in its player's team color, bold and flashing every
/// 500 ms once ready, as `InGameUI::draw` draws Zero Hour's superweapon timers (superweapons.md,
/// A cooldown may be public).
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

    /// Writes each player's timers, in the order of their players and then of their units and
    /// slots, into the lines, and hides the lines left over.
    fn show(
        (tick, rate): (Res<'_, SimTick>, Res<'_, MatchRate>),
        (names, match_names, colors): (
            Res<'_, NameTexts<ActionId>>,
            Res<'_, MatchNames>,
            Res<'_, MatchColors>,
        ),
        players: PlayerRows<'_, '_, PublicTimers>,
        mut lines: ResMut<'_, TimerLines>,
        mut texts: Query<
            '_,
            '_,
            (&mut Text, &mut TextColor, &mut TextFont, &mut Visibility),
            With<TimerLine>,
        >,
        mut line: Local<'_, String>,
        mut commands: Commands<'_, '_>,
    ) {
        let Some(teams) = match_names.teams() else {
            return;
        };
        let now = tick.start();
        let hz = NonZeroU64::from(rate.hz());
        let mut at = 0;
        for player_slot in (0..teams.players()).map(PlayerSlot::new) {
            let Some(timers) = players.of_player_slot(player_slot) else {
                continue;
            };
            let team = teams
                .of(player_slot)
                .expect("a player of the match has a team");
            let color = colors
                .teams()
                .nth(colors.place(team))
                .unwrap_or(Color::WHITE);
            for timer in timers.iter() {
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
mod tests {
    use campfire_actions::SlotTime;
    use campfire_sim::StableId;

    use super::*;

    #[test]
    fn a_timer_reads_its_minutes_and_seconds_left_rounded_up_and_flashes_once_ready() {
        // At 30 ticks a second, ready at tick 3000, waiting since tick 100: at tick 160 it is
        // ready by 3060, 2900 ticks on, 96.67 s, which rounds up to 97 s, 1:37.
        let hz = NonZeroU64::new(30).unwrap();
        let timer = |ready_at: u64, waits_from: Option<u64>| PublicTimer {
            unit: StableId::of_player(PlayerSlot::new(0)),
            slot: 0,
            action: ActionId::new(0),
            time: SlotTime {
                ready_at: Tick::new(ready_at),
                charges: None,
                toggle: false,
                waits_from: waits_from.map(Tick::new),
            },
        };
        let waiting = TimerLook::of(&timer(3000, Some(100)), Tick::new(160), hz);
        let cooling = TimerLook {
            seconds: 97,
            ready: false,
            shown: true,
        };
        assert_eq!(waiting, cooling);
        let mut line = String::new();
        waiting.write("Scud Storm", &mut line);
        assert_eq!(line, "Scud Storm: 1:37");
        // Ready by tick 30: at tick 29 one tick is left, which rounds up to 1 s; from tick 30,
        // 1000 ms, it reads 0:00, shown through tick 44, 1467 ms, hidden from tick 45, 1500 ms,
        // through tick 59, and shown again from tick 60, 2000 ms.
        let ready = timer(30, None);
        let look = |tick| TimerLook::of(&ready, Tick::new(tick), hz);
        assert_eq!(look(29).seconds, 1);
        let at = |shown| TimerLook {
            seconds: 0,
            ready: true,
            shown,
        };
        assert_eq!(
            [30, 44, 45, 59, 60].map(look),
            [true, true, false, false, true].map(at)
        );
        line.clear();
        look(30).write("Scud Storm", &mut line);
        assert_eq!(line, "Scud Storm: 0:00");
    }
}
