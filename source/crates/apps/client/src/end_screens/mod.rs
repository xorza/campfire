use core::cmp::Reverse;
use core::time::Duration;
use std::fmt::{self, Write as _};

use bevy::app::{App, Plugin, Update};
use bevy::asset::AssetServer;
use bevy::camera::visibility::Visibility;
use bevy::color::Color;
use bevy::ecs::change_detection::DetectChangesMut;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::lifecycle::Add;
use bevy::ecs::message::MessageWriter;
use bevy::ecs::observer::On;
use bevy::ecs::query::{Allow, With};
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::schedule::common_conditions::resource_exists;
use bevy::ecs::system::{Commands, Query, Res, ResMut, SystemParam};
use bevy::picking::events::PointerClick;
use bevy::picking::pointer::PointerButton;
use bevy::time::{Real, Time};
use bevy::ui::widget::{NodeImageMode, Text};
use bevy::ui::{BackgroundColor, GlobalZIndex, Node, PositionType, Val};
use bevy::window::{PrimaryWindow, Window, WindowCloseRequested};
use campfire_common::{ErrorReport, PlayerSlot};
use campfire_host::JoinState;
use campfire_mode::{MatchEnd, MatchMode, MatchTallies, PlayerSlotPicks, TallyId};
use campfire_names::MatchNames;
use campfire_sim::Unpredicted;
use tracing::error;

use crate::client_packages::ClientPackages;
use crate::engine_text::{EngineMessage, EngineText};
use crate::own_result::OwnResult;
use crate::view::client_data::MatchEnding;
use crate::view::client_data::end_binding::{EndBinding, RowPlaces};
use crate::view::match_colors::MatchColors;
use crate::window_layouts::drawn_layout::DrawnLayout;
use crate::window_layouts::drawn_window::DrawnWindow;
use crate::window_layouts::layout_sources::LayoutSources;

/// The screens of a match's end, of a mode whose package gives them: the banner of the player's
/// result over the match for its time, none for a draw or a spectator's, then the score screen
/// over the window, a row of each player from the highest score, until its leave button closes
/// the window (02-engine-core.md, A banner, then the score screen; 04-capabilities/games.md, Rows go by
/// score; 02-engine-core.md, Leaving ends the client).
#[derive(Debug)]
pub(crate) struct EndScreensPlugin;

/// Where the end's screens stand: the banner shows until `until` of the app's real time; the
/// score screen waits for the match's tallies; its layout spawned, its rows wait for its windows;
/// or it shows.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
enum EndShow {
    Banner { root: Entity, until: Duration },
    Waiting,
    Spawned { root: Entity },
    Shown,
}

/// The end's screens draw over the HUD's panels.
const OVER_HUD: GlobalZIndex = GlobalZIndex(1);

/// What the score screen reads as it spawns and fills its rows.
#[derive(SystemParam)]
struct ScoreReads<'w, 's> {
    ending: Res<'w, MatchEnding>,
    tallies: Query<'w, 's, &'static MatchTallies, Allow<Unpredicted>>,
    names: Res<'w, MatchNames>,
    mode: Option<Res<'w, MatchMode>>,
    colors: Res<'w, MatchColors>,
    join: Res<'w, JoinState>,
    packages: Res<'w, ClientPackages>,
    assets: Res<'w, AssetServer>,
    text: Res<'w, EngineText>,
}

/// What filling a row writes: the layout's windows, their lines and whether they show.
#[derive(SystemParam)]
struct RowWrites<'w, 's> {
    layouts: Query<'w, 's, &'static DrawnLayout>,
    windows: Query<'w, 's, &'static mut DrawnWindow>,
    lines: Query<'w, 's, &'static mut Text>,
    shown: Query<'w, 's, &'static mut Visibility>,
}

impl Plugin for EndScreensPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(Self::begin);
        app.add_systems(Update, Self::advance.run_if(resource_exists::<EndShow>));
    }
}

impl EndScreensPlugin {
    /// Begins the end's screens as the match's end reaches the client: its banner of a victory or
    /// a defeat, or the wait for the score screen.
    fn begin(
        added: On<'_, '_, Add<MatchEnd>>,
        ends: Query<'_, '_, &MatchEnd, Allow<Unpredicted>>,
        (ending, join, time): (
            Res<'_, MatchEnding>,
            Res<'_, JoinState>,
            Res<'_, Time<Real>>,
        ),
        (assets, packages): (Res<'_, AssetServer>, Res<'_, ClientPackages>),
        mut commands: Commands<'_, '_>,
    ) {
        let Some(binding) = &ending.0 else {
            return;
        };
        let end = ends.get(added.entity).expect("the match's end it reached");
        let banner = match OwnResult::of(end.result(), join.team()) {
            Some(OwnResult::Victory) => Some(&binding.victory),
            Some(OwnResult::Defeat) => Some(&binding.defeat),
            Some(OwnResult::Draw) | None => None,
        };
        let show = match banner {
            Some(layout) => {
                let sources = LayoutSources::of(&packages, &assets);
                let root = DrawnLayout::spawn(&mut commands, layout, sources);
                commands.entity(root).insert(OVER_HUD);
                EndShow::Banner {
                    root,
                    until: time.elapsed() + binding.shown,
                }
            }
            None => EndShow::Waiting,
        };
        commands.insert_resource(show);
    }

    /// Moves the end's screens on: the banner goes once its time passed; the score screen spawns
    /// once the match's tallies reached the client, or at once in a mode of none; its rows fill
    /// once its windows spawned.
    fn advance(
        mut show: ResMut<'_, EndShow>,
        time: Res<'_, Time<Real>>,
        reads: ScoreReads<'_, '_>,
        mut writes: RowWrites<'_, '_>,
        mut commands: Commands<'_, '_>,
    ) {
        let binding = (reads.ending.0.as_ref()).expect("the end shows of a binding");
        match *show {
            EndShow::Banner { root, until } => {
                if time.elapsed() >= until {
                    commands.entity(root).despawn();
                    *show = EndShow::Waiting;
                }
            }
            EndShow::Waiting => {
                if reads.tallies.is_empty() && reads.names.count::<TallyId>() > 0 {
                    return;
                }
                let backdrop = Node {
                    position_type: PositionType::Absolute,
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    ..Node::default()
                };
                let backdrop = commands
                    .spawn((backdrop, BackgroundColor(Color::BLACK), OVER_HUD))
                    .id();
                let sources = LayoutSources::of(&reads.packages, &reads.assets);
                let root = DrawnLayout::spawn(&mut commands, &binding.score, sources);
                commands.entity(root).insert(ChildOf(backdrop));
                *show = EndShow::Spawned { root };
            }
            EndShow::Spawned { root } => {
                let Ok(layout) = writes.layouts.get(root) else {
                    return;
                };
                commands
                    .entity(layout.window(binding.leave))
                    .observe(Self::leave);
                let rows: Vec<RowEntities> = (binding.rows.iter())
                    .map(|row| RowEntities::of(row, layout))
                    .collect();
                Self::fill(binding, &rows, &reads, &mut writes, &mut commands);
                *show = EndShow::Shown;
            }
            EndShow::Shown => {}
        }
    }

    /// Fills the score screen's rows, of the windows `rows`, one of each player from the
    /// highest score, as many as it has, each row's windows shown.
    fn fill(
        binding: &EndBinding,
        rows: &[RowEntities],
        reads: &ScoreReads<'_, '_>,
        writes: &mut RowWrites<'_, '_>,
        commands: &mut Commands<'_, '_>,
    ) {
        let Ok(tallies) = reads.tallies.single() else {
            return;
        };
        let scores: Vec<i64> = (0..tallies.player_slots())
            .map(|at| tallies.score(player_slot(at)))
            .collect();
        let choices = &reads.packages.packages.data().choices;
        let picks = PlayerSlotPicks::of_places(choices, reads.join.player_slot_picks())
            .inspect_err(|failure| {
                error!(error = %ErrorReport::of(failure), "the score screen shows no player's pick");
            })
            .ok();
        let sources = LayoutSources::of(&reads.packages, &reads.assets);
        let mut line = String::new();
        let order = rows_by_score(&scores);
        for ((row, entities), &player_slot) in binding.rows.iter().zip(rows).zip(&order) {
            let color = (reads.mode.as_ref())
                .and_then(|mode| mode.team_of(player_slot))
                .map(|team| reads.colors.team(team));
            line.clear();
            let number = player_slot.get() + 1;
            let name: [(&'static str, &dyn fmt::Display); 1] = [("number", &number)];
            reads
                .text
                .write(EngineMessage::PlayerName, &name, &mut line);
            Self::write(writes, entities.name, &line, color);
            for (cell, &window) in row.cells.iter().zip(&entities.cells) {
                line.clear();
                match reads.names.named::<TallyId>(cell.tally.as_str()) {
                    Some(tally) => {
                        let count = tallies.count(player_slot, tally);
                        write!(line, "{count}").expect("a String takes any text");
                    }
                    None => {
                        error!(tally = %cell.tally, "a score cell's tally is none of the mode's");
                    }
                }
                Self::write(writes, window, &line, color);
            }
            let Some(window) = entities.icon else {
                continue;
            };
            let icon = (binding.icons.as_ref())
                .zip(picks.as_ref())
                .and_then(|(icons, picks)| {
                    let value = picks.value(choices, player_slot, &icons.choice)?;
                    icons.icons.get(value)
                });
            if let Some(icon) = icon
                && let Ok(mut drawn) = writes.windows.get_mut(window)
            {
                drawn.draw_image(
                    commands,
                    window,
                    sources.image(icon, NodeImageMode::Stretch),
                );
            }
            if let Ok(mut shown) = writes.shown.get_mut(window) {
                shown.set_if_neq(Visibility::Inherited);
            }
        }
    }

    /// Shows the window `window` with the line `line`, in `color` when it has one.
    fn write(writes: &mut RowWrites<'_, '_>, window: Entity, line: &str, color: Option<Color>) {
        if let Ok(mut drawn) = writes.windows.get_mut(window) {
            if let Some(color) = color {
                drawn.color_text(color);
            }
            if let Some(text) = drawn.text()
                && let Ok(mut shown) = writes.lines.get_mut(text.entity)
                && shown.0 != line
            {
                line.clone_into(&mut shown.0);
            }
        }
        if let Ok(mut shown) = writes.shown.get_mut(window) {
            shown.set_if_neq(Visibility::Inherited);
        }
    }

    /// Closes the window as the leave button is clicked, as the window's own close does
    /// (08-sessions.md, A closed window leaves its match).
    fn leave(
        click: On<'_, '_, PointerClick>,
        windows: Query<'_, '_, Entity, (With<Window>, With<PrimaryWindow>)>,
        mut close: MessageWriter<'_, WindowCloseRequested>,
    ) {
        if click.button != PointerButton::Primary {
            return;
        }
        for window in &windows {
            close.write(WindowCloseRequested { window });
        }
    }
}

/// The windows of a score row: its player's name's, its cells', and its icon's.
#[derive(Debug)]
struct RowEntities {
    name: Entity,
    cells: Vec<Entity>,
    icon: Option<Entity>,
}

impl RowEntities {
    /// The windows of `row` in `layout`.
    fn of(row: &RowPlaces, layout: &DrawnLayout) -> Self {
        Self {
            name: layout.window(row.name),
            cells: row
                .cells
                .iter()
                .map(|cell| layout.window(cell.window))
                .collect(),
            icon: row.icon.map(|icon| layout.window(icon)),
        }
    }
}

/// The player slot at `at`.
fn player_slot(at: usize) -> PlayerSlot {
    PlayerSlot::new(u32::try_from(at).expect("a player slot's place fits u32"))
}

/// The player slots of `scores`, each by its slot's place, from the highest score; a tie keeps
/// the slots' order.
fn rows_by_score(scores: &[i64]) -> Vec<PlayerSlot> {
    let mut order: Vec<PlayerSlot> = (0..scores.len()).map(player_slot).collect();
    order.sort_by_key(|player_slot| Reverse(scores[player_slot.index()]));
    order
}

#[cfg(test)]
mod tests;
