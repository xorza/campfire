use std::collections::BTreeMap;
use std::fmt;

use bevy::app::{App, Plugin, Startup, Update};
use bevy::asset::AssetServer;
use bevy::camera::visibility::Visibility;
use bevy::color::Color;
use bevy::ecs::change_detection::DetectChanges;
use bevy::ecs::change_detection::Ref;
use bevy::ecs::entity::Entity;
use bevy::ecs::lifecycle::RemovedComponents;
use bevy::ecs::observer::On;
use bevy::ecs::query::{Added, Allow, Has};
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::schedule::common_conditions::{resource_added, resource_exists};
use bevy::ecs::system::{Commands, Local, Query, Res, ResMut, SystemParam};
use bevy::input::ButtonInput;
use bevy::input::keyboard::KeyCode;
use bevy::picking::events::PointerClick;
use bevy::picking::pointer::PointerButton;
use bevy::ui::GlobalZIndex;
use campfire_client_files::StateText;
use campfire_common::{DeclaredName, PlayerSlot};
use campfire_mode::MatchPicks;
use campfire_players::{OutOfPlay, Player};
use campfire_sim::Unpredicted;
use campfire_values::Team;

use crate::client_packages::ClientPackages;
use crate::engine_text::{EngineMessage, EngineText};
use crate::input_map::{Act, InputMap};
use crate::view::bar_homes::{BarHomes, BarSystems};
use crate::view::client_data::MatchDiplomacy;
use crate::view::client_data::diplomacy_binding::DiplomacyBinding;
use crate::view::match_colors::MatchColors;
use crate::view::view_systems::ViewSystems;
use crate::view::wearer::Wearer;
use crate::window_layouts::drawn_layout::DrawnLayout;
use crate::window_layouts::drawn_window::DrawnWindow;
use crate::window_layouts::layout_sources::LayoutSources;
use crate::window_layouts::window_lines::WindowLines;

/// The diplomacy screen (02-engine-core.md, The diplomacy screen): hidden until the keys file's
/// chord or the control bar's button shows it, and hidden again by either or its close button;
/// while it shows, a row of each player in the order of their player slots, its name, its side and
/// its team in its color and its state in the state's, as Zero Hour's
/// `PopulateInGameDiplomacyPopup` writes them, and the rows past the players hidden.
#[derive(Debug)]
pub(crate) struct DiplomacyPlugin;

/// The screen laid: its root, each row's text windows, the texts it writes, each read once, and
/// whether it shows.
#[derive(Resource, Debug)]
struct Diplomacy {
    root: Entity,
    rows: Vec<RowWindows>,
    texts: ScreenTexts,
    shown: bool,
}

/// The windows of a row: its player's, its side's, its team's and its state's.
#[derive(Debug, Clone, Copy)]
struct RowWindows {
    player: Entity,
    side: Entity,
    team: Entity,
    state: Entity,
}

/// What the screen writes: the choice of its sides and each value's text, each team's name by
/// its place among the mode's, and the text and the color of a player in play and out of it.
#[derive(Debug)]
struct ScreenTexts {
    choice: Option<DeclaredName>,
    sides: BTreeMap<DeclaredName, String>,
    teams: Vec<String>,
    playing: StateLine,
    out: StateLine,
}

/// How a player's state shows: its text, in its color.
#[derive(Debug)]
struct StateLine {
    text: String,
    color: Color,
}

/// The screen's layout spawned, its windows not yet: its root.
#[derive(Resource, Debug)]
struct DiplomacyLaid {
    root: Entity,
}

/// A player as its row shows it.
#[derive(Debug, Clone, Copy)]
struct RowPlayer {
    player_slot: PlayerSlot,
    team: Team,
    out: bool,
}

/// The screen draws over the HUD's panels and the control bar, as the end's screens do.
const OVER_HUD: GlobalZIndex = GlobalZIndex(1);

/// A player as a row reads it: its player slot, its team, and whether it is out of play.
type ShownPlayer = (Ref<'static, Player>, Ref<'static, Team>, Has<OutOfPlay>);

/// What the screen's rows are written from, whose change writes them again.
#[derive(SystemParam)]
struct RowSources<'w, 's> {
    players: Query<'w, 's, ShownPlayer, Allow<Unpredicted>>,
    added_outs: Query<'w, 's, (), (Added<OutOfPlay>, Allow<Unpredicted>)>,
    removed_outs: RemovedComponents<'w, 's, OutOfPlay>,
    picks: Query<'w, 's, Ref<'static, MatchPicks>, Allow<Unpredicted>>,
    colors: Res<'w, MatchColors>,
    packages: Res<'w, ClientPackages>,
    engine: Res<'w, EngineText>,
}

impl Plugin for DiplomacyPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, (Self::lay, Self::home).chain());
        app.add_systems(
            Update,
            (
                Self::bar_button
                    .run_if(resource_added::<BarHomes>)
                    .after(BarSystems),
                (Self::toggle, Self::show).chain().after(ViewSystems),
            )
                .run_if(resource_exists::<Diplomacy>),
        );
    }
}

impl DiplomacyPlugin {
    /// Spawns the screen's layout hidden, over the HUD.
    fn lay(
        diplomacy: Res<'_, MatchDiplomacy>,
        (assets, packages): (Res<'_, AssetServer>, Res<'_, ClientPackages>),
        mut commands: Commands<'_, '_>,
    ) {
        let Some(binding) = &diplomacy.0 else {
            return;
        };
        let sources = LayoutSources::of(&packages, &assets);
        let root = DrawnLayout::spawn(&mut commands, &binding.layout, sources);
        commands.entity(root).insert((Visibility::Hidden, OVER_HUD));
        commands.insert_resource(DiplomacyLaid { root });
    }

    /// Finds the screen's windows, its layout now spawned, has its close button hide it, and
    /// reads the texts it writes.
    fn home(
        laid: Option<Res<'_, DiplomacyLaid>>,
        diplomacy: Res<'_, MatchDiplomacy>,
        (assets, packages): (Res<'_, AssetServer>, Res<'_, ClientPackages>),
        layouts: Query<'_, '_, &DrawnLayout>,
        windows: Query<'_, '_, &DrawnWindow>,
        mut commands: Commands<'_, '_>,
    ) {
        let Some(laid) = laid else {
            return;
        };
        let binding = diplomacy.0.as_ref().expect("a laid screen is bound");
        let drawn = layouts.get(laid.root).expect("a laid screen is drawn");
        let text = |place: usize| {
            let window = drawn.window(place);
            let shown = windows.get(window).expect("a layout's window is drawn");
            assert!(shown.text().is_some(), "a bound row's window has a text");
            window
        };
        let rows = (binding.rows.iter())
            .map(|row| RowWindows {
                player: text(row.player),
                side: text(row.side),
                team: text(row.team),
                state: text(row.state),
            })
            .collect();
        commands
            .entity(drawn.window(binding.close))
            .observe(Self::click_close);
        let sources = LayoutSources::of(&packages, &assets);
        commands.insert_resource(Diplomacy {
            root: laid.root,
            rows,
            texts: ScreenTexts::read(binding, &packages, sources),
            shown: false,
        });
        commands.remove_resource::<DiplomacyLaid>();
    }

    /// Has the control bar's button show and hide the screen, the bar now laid.
    fn bar_button(bar: Res<'_, BarHomes>, mut commands: Commands<'_, '_>) {
        commands.entity(bar.diplomacy).observe(Self::click_bar);
    }

    /// A left click on the bar's button shows the screen, or hides it, as `ToggleDiplomacy` does.
    fn click_bar(click: On<'_, '_, PointerClick>, mut diplomacy: ResMut<'_, Diplomacy>) {
        if click.button == PointerButton::Primary {
            diplomacy.shown = !diplomacy.shown;
        }
    }

    /// A left click on the close button hides the screen, as `HideDiplomacy` does.
    fn click_close(click: On<'_, '_, PointerClick>, mut diplomacy: ResMut<'_, Diplomacy>) {
        if click.button == PointerButton::Primary {
            diplomacy.shown = false;
        }
    }

    /// The chord shows the screen, or hides it, as `MSG_META_DIPLOMACY` toggles it.
    fn toggle(
        (input, keys): (Res<'_, InputMap>, Res<'_, ButtonInput<KeyCode>>),
        mut diplomacy: ResMut<'_, Diplomacy>,
    ) {
        if input.pressed(Act::Diplomacy, &keys) {
            diplomacy.shown = !diplomacy.shown;
        }
    }

    /// Shows or hides the screen as it opened or closed, and writes its rows as it opens and,
    /// while it shows, as a player's team, its pick or whether it is out of play changes,
    /// `line` the scratch of a player's name and `players` of the players in their order.
    fn show(
        diplomacy: Res<'_, Diplomacy>,
        mut sources: RowSources<'_, '_>,
        mut writes: WindowLines<'_, '_>,
        mut line: Local<'_, String>,
        mut players: Local<'_, Vec<RowPlayer>>,
    ) {
        let opened = diplomacy.is_changed();
        let regained = sources.removed_outs.read().count() > 0;
        if opened {
            let visibility = if diplomacy.shown {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
            writes.show(diplomacy.root, visibility);
        }
        if !diplomacy.shown {
            return;
        }
        let picks = sources.picks.single().ok();
        let changed = opened
            || regained
            || !sources.added_outs.is_empty()
            || picks.as_ref().is_some_and(DetectChanges::is_changed)
            || (sources.players.iter())
                .any(|(player, team, _)| player.is_added() || team.is_changed());
        if !changed {
            return;
        }
        players.clear();
        for (player, team, out) in &sources.players {
            players.push(RowPlayer {
                player_slot: player.player_slot(),
                team: *team,
                out,
            });
        }
        players.sort_unstable_by_key(|player| player.player_slot);
        let choices = &sources.packages.packages.data().choices;
        let texts = &diplomacy.texts;
        for (at, row) in diplomacy.rows.iter().enumerate() {
            let Some(shown) = players.get(at) else {
                for window in row.windows() {
                    writes.show(window, Visibility::Hidden);
                }
                continue;
            };
            let color = sources.colors.color(Wearer::Player(shown.player_slot));
            line.clear();
            let number = shown.player_slot.get() + 1;
            let name: [(&'static str, &dyn fmt::Display); 1] = [("number", &number)];
            sources
                .engine
                .write(EngineMessage::PlayerName, &name, &mut line);
            writes.write(row.player, &line, color);
            let side = (texts.choice.as_ref())
                .zip(picks.as_deref())
                .and_then(|(choice, picks)| picks.value(choices, shown.player_slot, choice))
                .and_then(|value| texts.sides.get(value));
            writes.write(row.side, side.map_or("", String::as_str), color);
            let team = texts.teams.get(usize::from(shown.team.get()));
            writes.write(row.team, team.map_or("", String::as_str), color);
            let state = if shown.out {
                &texts.out
            } else {
                &texts.playing
            };
            writes.write(row.state, &state.text, state.color);
        }
    }
}

impl RowWindows {
    /// Its windows, from its player's.
    const fn windows(self) -> [Entity; 4] {
        [self.player, self.side, self.team, self.state]
    }
}

impl ScreenTexts {
    /// The texts `binding` names, of `sources`, and each of the mode's teams' names, by its place
    /// among the manifest's teams.
    fn read(
        binding: &DiplomacyBinding,
        packages: &ClientPackages,
        sources: LayoutSources<'_>,
    ) -> Self {
        let data = packages.packages.data();
        let teams = (packages.packages.manifest().teams.iter())
            .map(|team| {
                (data.teams.get(&team.name)).map_or_else(String::new, |own| sources.text(&own.name))
            })
            .collect();
        let state = |state: &StateText| {
            let [r, g, b] = state.color;
            StateLine {
                text: sources.text(&state.text),
                color: Color::srgb_u8(r, g, b),
            }
        };
        Self {
            choice: binding.sides.as_ref().map(|sides| sides.choice.clone()),
            sides: (binding.sides.iter())
                .flat_map(|sides| &sides.texts)
                .map(|(value, text)| (value.clone(), sources.text(text)))
                .collect(),
            teams,
            playing: state(&binding.playing),
            out: state(&binding.out),
        }
    }
}

#[cfg(test)]
mod tests;
