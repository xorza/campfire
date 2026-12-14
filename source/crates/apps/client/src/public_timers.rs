use std::fmt::Write as _;
use std::num::NonZeroU64;

use bevy::app::{App, Plugin, Startup, Update};
use bevy::camera::visibility::Visibility;
use bevy::color::Color;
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
use campfire_values::{ActionId, Team};

use crate::name_texts::NameTexts;
use crate::ui_style::font;
use crate::view::match_colors::MatchColors;
use crate::view::view_systems::ViewSystems;

/// Every player's public cooldowns at the window's top right, one line each, the action's name
/// and the whole minutes and seconds left, in its player's team color, bold and flashing every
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
        players: Query<'_, '_, (Entity, &Player, &Team, &PublicTimers), Allow<Unpredicted>>,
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
        for &(_, player) in &*order {
            let (.., &team, timers) = players.get(player).expect("a player the frame listed");
            let color = colors
                .teams()
                .nth(colors.place(team))
                .unwrap_or(Color::WHITE);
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
mod tests {
    use std::num::NonZeroU32;

    use campfire_actions::internals::TestAction;
    use campfire_actions::{ActionKind, ActionRange, Actions, Aim, SlotTime};
    use campfire_client_files::TeamColors;
    use campfire_names::MatchNames;
    use campfire_sim::StableId;

    use super::*;
    use crate::test_app;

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

    #[test]
    fn each_players_timers_show_in_the_order_of_their_slots_in_their_teams_colors_a_kept_one_once()
    {
        // A client holds no mode's teams, only the players' entities: player 1, of team 1, spawns
        // before player 0, of team 0, and its line still comes second. At tick 0 and 30 ticks a
        // second, 2910 ticks are 97 s, 1:37, 7200 are 240 s, 4:00, and 900 are 30 s, 0:30. Carpet
        // Bomb and Twin Bomb keep their player's cooldown under Carpet Bomb's: player 0's units
        // 11, 12 and 13 show its line once, of the first, 11.
        let mut app = test_app::view();
        app.insert_resource(MatchRate::new(NonZeroU32::new(30).unwrap()));
        let names = ["Scud Storm", "Particle Cannon", "Carpet Bomb", "Twin Bomb"];
        app.init_resource::<MatchNames>();
        let cast = || {
            TestAction::new(
                ActionKind::Cast,
                Aim::None,
                ActionRange::Global,
                Ticks::ZERO,
            )
        };
        let ids = names.map(|name| Actions::add(app.world_mut(), name, cast()));
        assert_eq!(ids, [0, 1, 2, 3].map(ActionId::new));
        let mut book = app.world().resource::<ActionBook>().clone();
        book.keep_on_player(ids[2], ids[2]);
        book.keep_on_player(ids[3], ids[2]);
        app.insert_resource(book);
        let names = names.map(String::from);
        app.insert_resource(names.into_iter().collect::<NameTexts<ActionId>>());
        app.add_plugins(PublicTimersPlugin);
        let timer = |unit: u32, action: u32, ready_at: u64| PublicTimer {
            unit: StableId::of_player(PlayerSlot::new(unit)),
            slot: 0,
            action: ActionId::new(action),
            time: SlotTime {
                ready_at: Tick::new(ready_at),
                charges: None,
                toggle: false,
                waits_from: None,
            },
        };
        let player = |slot: u32, team: u8, timers: Vec<PublicTimer>| {
            let player = Player::new(PlayerSlot::new(slot));
            (player, Team::new(team), PublicTimers::sorted(timers))
        };
        let world = app.world_mut();
        world.spawn(player(1, 1, vec![timer(20, 1, 7200)]));
        let carpets = vec![
            timer(10, 0, 2910),
            timer(11, 2, 900),
            timer(12, 3, 900),
            timer(13, 2, 900),
        ];
        world.spawn(player(0, 0, carpets));
        // The lines spawn with the first frame's commands and are written from the second.
        app.update();
        app.update();
        let lines = app.world().resource::<TimerLines>().lines.clone();
        let shown = lines.iter().map(|&line| {
            let line = app.world().entity(line);
            let text = line.get::<Text>().unwrap().0.clone();
            (text, line.get::<TextColor>().unwrap().0)
        });
        let colors = TeamColors::default();
        let color = |team: usize| {
            let [r, g, b] = colors.colors()[team];
            Color::srgb_u8(r, g, b)
        };
        assert_eq!(
            shown.collect::<Vec<_>>(),
            [
                ("Scud Storm: 1:37".to_owned(), color(0)),
                ("Carpet Bomb: 0:30".to_owned(), color(0)),
                ("Particle Cannon: 4:00".to_owned(), color(1)),
            ]
        );
    }
}
