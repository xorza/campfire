use core::time::Duration;
use std::fmt::{self, Write as _};

use bevy::app::{App, Plugin, Update};
use bevy::asset::AssetServer;
use bevy::camera::visibility::Visibility;
use bevy::color::Color;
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
use bevy::ui::widget::NodeImageMode;
use bevy::ui::{BackgroundColor, GlobalZIndex, Node, PositionType, Val};
use bevy::window::{PrimaryWindow, Window, WindowCloseRequested};
use campfire_client_files::ScorePicks;
use campfire_common::{DeclaredName, PlayerSlot};
use campfire_host::JoinState;
use campfire_mode::{MapPlays, MatchEnd, MatchPicks, MatchTallies, TallyId};
use campfire_names::MatchNames;
use campfire_players::Player;
use campfire_sim::Unpredicted;
use campfire_values::{Relations, Team};
use tracing::error;

use crate::client_packages::ClientPackages;
use crate::end_screens::score_line::{ScoreLine, ScoredPlayer, SidePlayer};
use crate::engine_text::{EngineMessage, EngineText};
use crate::own_result::OwnResult;
use crate::view::client_data::MatchEnding;
use crate::view::client_data::end_binding::RowPlaces;
use crate::view::match_colors::MatchColors;
use crate::view::wearer::Wearer;
use crate::window_layouts::drawn_layout::DrawnLayout;
use crate::window_layouts::layout_sources::LayoutSources;
use crate::window_layouts::window_lines::WindowLines;

/// The screens of a match's end, of a mode whose package gives them: the banner of the player's
/// result over the match for its time, none for a draw or a spectator's, then the score screen
/// over the window, a row of each player from the highest score, or of each side of a map that
/// declares its players, until its leave button closes the window (02-engine-core.md, A banner,
/// then the score screen; 04-capabilities/games.md, Rows go by score;
/// 04-capabilities/games.md, A map's players are summed by side; 02-engine-core.md, The score
/// screen's leave ends its match).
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
    colors: Res<'w, MatchColors>,
    picks: Query<'w, 's, &'static MatchPicks, Allow<Unpredicted>>,
    relations: Query<'w, 's, &'static Relations, Allow<Unpredicted>>,
    players: Query<'w, 's, (&'static Player, &'static Team), Allow<Unpredicted>>,
    join: Res<'w, JoinState>,
    packages: Res<'w, ClientPackages>,
    assets: Res<'w, AssetServer>,
    text: Res<'w, EngineText>,
}

/// What the score screen writes: the layout's windows, their lines, and the commands that draw
/// their images.
#[derive(SystemParam)]
struct RowWrites<'w, 's> {
    layouts: Query<'w, 's, &'static DrawnLayout>,
    lines: WindowLines<'w, 's>,
    commands: Commands<'w, 's>,
}

impl ScoreReads<'_, '_> {
    /// Player `player_slot`'s pick of the choice `choice`; none of a choice it picked nothing of.
    fn pick(&self, choice: &DeclaredName, player_slot: PlayerSlot) -> Option<&DeclaredName> {
        let choices = &self.packages.packages.data().choices;
        self.picks
            .single()
            .ok()?
            .value(choices, player_slot, choice)
    }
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
    ) {
        let binding = (reads.ending.0.as_ref()).expect("the end shows of a binding");
        let commands = &mut writes.commands;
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
                let root = DrawnLayout::spawn(commands, &binding.score, sources);
                commands.entity(root).insert(ChildOf(backdrop));
                *show = EndShow::Spawned { root };
            }
            EndShow::Spawned { root } => {
                let Ok(layout) = writes.layouts.get(root) else {
                    return;
                };
                let leave = layout.window(binding.leave);
                let screen = ScreenEntities {
                    rows: (binding.rows.iter())
                        .map(|row| RowEntities::of(row, layout))
                        .collect(),
                    backdrop: binding.backdrop.map(|backdrop| layout.window(backdrop)),
                };
                writes.commands.entity(leave).observe(Self::leave);
                Self::fill(&screen, &reads, &mut writes);
                *show = EndShow::Shown;
            }
            EndShow::Shown => {}
        }
    }

    /// Fills the score screen's rows, of the windows of `screen`, of the lines `lines` gives, as
    /// many as it has, each row's windows shown, in the color and the icon of its last player, as
    /// `grabSinglePlayerInfo` leaves a side's; and on a map that declares its players, draws the
    /// backdrop of the client's own player's pick, a spectator's screen keeping its own.
    fn fill(screen: &ScreenEntities, reads: &ScoreReads<'_, '_>, writes: &mut RowWrites<'_, '_>) {
        let Ok(tallies) = reads.tallies.single() else {
            return;
        };
        let binding = (reads.ending.0.as_ref()).expect("the end shows of a binding");
        let picks = binding.picks.as_ref();
        let lines = Self::lines(picks, tallies, reads);
        let sources = LayoutSources::of(&reads.packages, &reads.assets);
        let commands = &mut writes.commands;
        let sides = picks.and_then(|picks| Some((picks, picks.sides.as_ref()?.backdrop()?)));
        if let (Some((picks, backdrop)), Some(window)) = (sides, screen.backdrop)
            && !reads.packages.packages.map().players.is_empty()
            && let Some(own) = reads.join.player_slot()
            && let Some(image) =
                (reads.pick(&picks.choice, own)).and_then(|pick| backdrop.images.get(pick))
            && let Ok(mut drawn) = writes.lines.windows.get_mut(window)
        {
            drawn.draw_image(
                commands,
                window,
                sources.image(image, NodeImageMode::Stretch),
            );
        }
        let mut line = String::new();
        for ((row, entities), shown) in binding.rows.iter().zip(&screen.rows).zip(&lines) {
            let color = reads.colors.color(Wearer::Player(shown.last()));
            line.clear();
            if let Some(name) = &shown.name {
                line.push_str(&sources.text(name));
            } else {
                let number = shown.last().get() + 1;
                let name: [(&'static str, &dyn fmt::Display); 1] = [("number", &number)];
                (reads.text).write(EngineMessage::PlayerName, &name, &mut line);
            }
            writes.lines.write(entities.name, &line, color);
            for (cell, &window) in row.cells.iter().zip(&entities.cells) {
                line.clear();
                match reads.names.named::<TallyId>(cell.tally.as_str()) {
                    Some(tally) => {
                        let counts = shown.players.iter().map(|&slot| tallies.count(slot, tally));
                        let count = counts.fold(0_i64, i64::saturating_add);
                        write!(line, "{count}").expect("a String takes any text");
                    }
                    None => {
                        error!(tally = %cell.tally, "a score cell's tally is none of the mode's");
                    }
                }
                writes.lines.write(window, &line, color);
            }
            let Some(window) = entities.icon else {
                continue;
            };
            let icon = picks.and_then(|picks| {
                let value = reads.pick(&picks.choice, shown.last())?;
                picks.icons.get(value)
            });
            if let Some(icon) = icon
                && let Ok(mut drawn) = writes.lines.windows.get_mut(window)
            {
                drawn.draw_image(
                    commands,
                    window,
                    sources.image(icon, NodeImageMode::Stretch),
                );
            }
            writes.lines.show(window, Visibility::Inherited);
        }
    }

    /// The lines of the score screen: of a map that declares its players, where `picks` sum them
    /// by side, the client's own player's, or for a spectator the first person's, then each
    /// side's; else each player's, from the highest score. A player whose score the match leaves
    /// out has no line but its own (04-capabilities/games.md, A player's score may be left out).
    fn lines(
        picks: Option<&ScorePicks>,
        tallies: &MatchTallies,
        reads: &ScoreReads<'_, '_>,
    ) -> Vec<ScoreLine> {
        let player_slots = (0..tallies.player_slots())
            .map(|at| PlayerSlot::new(u32::try_from(at).expect("a player slot fits u32")));
        let shown = player_slots.filter(|&player_slot| tallies.shows(player_slot));
        let map = &reads.packages.packages.map().players;
        let sides = picks.and_then(|picks| Some((picks, picks.sides.as_ref()?)));
        let Some((picks, sides)) = sides.filter(|_| !map.is_empty()) else {
            return ScoreLine::by_score(shown.map(|player_slot| ScoredPlayer {
                player_slot,
                score: tallies.score(player_slot),
            }));
        };
        let own = reads.join.player_slot().unwrap_or_else(|| {
            let person = map
                .iter()
                .position(|player| player.plays == MapPlays::Person);
            let person = u32::try_from(person.unwrap_or(0)).expect("a player slot fits u32");
            PlayerSlot::new(person)
        });
        let relations = reads.relations.single().ok();
        let team = |player_slot: PlayerSlot| {
            let mut players = reads.players.iter();
            let of = players.find(|(player, _)| player.player_slot() == player_slot);
            of.map(|(_, &team)| team)
        };
        let others = shown.filter(|&player_slot| player_slot != own);
        let others = others.filter_map(|player_slot| {
            Some(SidePlayer {
                player_slot,
                relation: relations?.between(team(own)?, team(player_slot)?),
                pick: reads.pick(&picks.choice, player_slot)?,
            })
        });
        ScoreLine::by_side(sides, own, &others.collect::<Vec<_>>())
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

/// The windows of the score screen the client fills: each row's, and its sides' backdrop's, if
/// it draws one.
#[derive(Debug)]
struct ScreenEntities {
    rows: Vec<RowEntities>,
    backdrop: Option<Entity>,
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

mod score_line;
#[cfg(test)]
mod tests;
