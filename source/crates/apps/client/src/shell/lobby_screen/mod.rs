use std::ffi::OsString;

use bevy::app::{App, Plugin, Startup, Update};
use bevy::asset::AssetServer;
use bevy::camera::visibility::Visibility;
use bevy::color::Color;
use bevy::ecs::change_detection::{DetectChanges, DetectChangesMut};
use bevy::ecs::component::Component;
use bevy::ecs::observer::On;
use bevy::ecs::query::{Added, Has, With};
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::schedule::common_conditions::resource_changed;
use bevy::ecs::system::{Commands, Query, Res, ResMut, Single, SystemParam};
use bevy::picking::events::PointerClick;
use bevy::picking::pointer::PointerButton;
use bevy::ui::InteractionDisabled;
use campfire_client_files::SettingsFile;
use campfire_common::PackageFingerprint;
use campfire_host::{ClientLayout, UnixClock};
use campfire_protocol::{ListingPhase, ListingTag, NostrEvent, RelayUrl, ServerListing};
use campfire_relays::{NostrFilter, RelayReader, TagFilter};

use crate::command_line::ShellArgs;
use crate::shell::ShellMode;
use crate::shell::lobby_binding::{LobbyBinding, LobbyControl};
use crate::shell::lobby_listings::{ListingKey, ListingOffer, LobbyListings};
use crate::shell::match_process::{MatchProcess, MatchProgram};
use crate::shell::shell_maps::ShellMaps;
use crate::shell::shell_screen::ShellScreen;
use crate::window_layouts::drawn_layout::DrawnLayout;
use crate::window_layouts::list_rows::{ListCell, ListRow, ListRows};
use crate::window_layouts::row_chosen::RowChosen;
use crate::window_layouts::row_taken::RowTaken;

/// The shell's lobby, of a mode whose shell file gives one: the sessions of the mode its servers
/// list on the player's relays, read while it shows, and its join, which plays the chosen one in
/// a process of its own (02-engine-core.md, The lobby is a screen of the shell; 02-engine-core.md, A match
/// is the shell's child process).
#[derive(Debug)]
pub(crate) struct LobbyScreenPlugin;

/// What the lobby lists: the player's relays, a reader of them while it shows, the listings it
/// took, the sessions in the order of its rows, and the one chosen.
#[derive(Resource, Debug)]
pub(crate) struct LobbyState {
    relays: Vec<RelayUrl>,
    mode: PackageFingerprint,
    clock: UnixClock,
    reader: Option<RelayReader>,
    /// The events the reader gave that the listings have not checked, which the reader gives
    /// more of once they are all checked, so they are no more than it holds.
    read: Vec<NostrEvent>,
    listings: LobbyListings,
    rows: Vec<ListingKey>,
    chosen: Option<ListingKey>,
}

/// The lobby's root.
#[derive(Component, Debug)]
struct LobbyRoot;

/// What the lobby shows its sessions by: its binding, its layout's windows, and whether its join
/// is disabled.
#[derive(SystemParam)]
struct LobbyWindows<'w, 's> {
    binding: Res<'w, LobbyBinding>,
    layout: Single<'w, 's, &'static DrawnLayout, With<LobbyRoot>>,
    disabled: Query<'w, 's, Has<InteractionDisabled>>,
    commands: Commands<'w, 's>,
}

/// What a join reads to play the chosen session.
#[derive(SystemParam)]
struct JoinStart<'w> {
    program: Res<'w, MatchProgram>,
    args: Res<'w, ShellArgs>,
}

/// The color of a row of a session the player cannot take a free slot of, playing or full.
const UNJOINABLE: Color = Color::srgb_u8(128, 128, 128);

impl Plugin for LobbyScreenPlugin {
    fn build(&self, app: &mut App) {
        // A lobby reads every relay a player names.
        const {
            assert!(SettingsFile::MOST_RELAYS <= RelayReader::MOST_RELAYS);
        };
        app.add_systems(Startup, Self::open);
        app.add_systems(
            Update,
            (
                Self::bind,
                Self::show.run_if(resource_changed::<ShellScreen>),
                Self::follow,
            )
                .chain(),
        );
        app.add_observer(Self::choose);
        app.add_observer(Self::take);
        app.add_observer(Self::click);
    }
}

impl LobbyScreenPlugin {
    /// Spawns the lobby, hidden until the main menu opens it.
    fn open(
        binding: Res<'_, LobbyBinding>,
        mode: Res<'_, ShellMode>,
        assets: Res<'_, AssetServer>,
        mut commands: Commands<'_, '_>,
    ) {
        let sources = mode.layout_sources(&assets);
        let root = DrawnLayout::spawn(&mut commands, &binding.layout, sources);
        commands
            .entity(root)
            .insert((LobbyRoot, Visibility::Hidden));
    }

    /// Gives each window of the lobby what it does as its layout spawns, its join disabled until
    /// a session is chosen.
    fn bind(
        layouts: Query<'_, '_, &DrawnLayout, (Added<DrawnLayout>, With<LobbyRoot>)>,
        binding: Res<'_, LobbyBinding>,
        mut commands: Commands<'_, '_>,
    ) {
        for layout in &layouts {
            for bound in &binding.controls {
                let mut window = commands.entity(layout.window(bound.window));
                window.insert(bound.control);
                if bound.control == LobbyControl::Join {
                    window.insert(InteractionDisabled);
                }
            }
        }
    }

    /// Shows the lobby while the shell shows it.
    fn show(
        screen: Res<'_, ShellScreen>,
        mut visibility: Single<'_, '_, &mut Visibility, With<LobbyRoot>>,
    ) {
        visibility.set_if_neq(if *screen == ShellScreen::Lobby {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }

    /// Reads the relays while the lobby shows and no match plays, its reader closed otherwise,
    /// takes the listings they give, a frame's most, drops those that expired, and shows the
    /// sessions as they change or the lobby opens.
    fn follow(
        screen: Res<'_, ShellScreen>,
        process: Option<Res<'_, MatchProcess>>,
        maps: Res<'_, ShellMaps>,
        mut state: ResMut<'_, LobbyState>,
        mut windows: LobbyWindows<'_, '_>,
    ) {
        if *screen != ShellScreen::Lobby || process.is_some() {
            if state.reader.is_some() {
                state.reader = None;
            }
            return;
        }
        let state = &mut *state;
        let reader = state.reader.get_or_insert_with(|| {
            let mode = TagFilter::new(ListingTag::Mode.name(), vec![state.mode.to_string()]);
            let filter = NostrFilter {
                kinds: vec![ServerListing::KIND],
                tags: vec![mode],
            };
            RelayReader::start(state.relays.clone(), &filter)
        });
        if state.read.is_empty() {
            reader.drain(&mut state.read);
        }
        let now = state.clock.unix_now();
        let offer = ListingOffer {
            mode: state.mode,
            maps: &maps,
        };
        let took = state.listings.take(&mut state.read, offer, now);
        let expired = state.listings.expire(now);
        if took || expired || screen.is_changed() {
            windows.show(state, &maps);
        }
    }

    /// Chooses the session of the row the player chose, which the join then plays.
    fn choose(
        chosen: On<'_, '_, RowChosen>,
        controls: Query<'_, '_, &LobbyControl>,
        mut state: ResMut<'_, LobbyState>,
        mut windows: LobbyWindows<'_, '_>,
    ) {
        if controls.get(chosen.entity) != Ok(&LobbyControl::Sessions) {
            return;
        }
        state.chosen = Some(state.rows[chosen.place]);
        windows.disable_join(false);
    }

    /// Joins a session double-clicked in the list.
    fn take(
        taken: On<'_, '_, RowTaken>,
        controls: Query<'_, '_, &LobbyControl>,
        state: Res<'_, LobbyState>,
        start: JoinStart<'_>,
        commands: Commands<'_, '_>,
    ) {
        if controls.get(taken.entity) == Ok(&LobbyControl::Sessions) {
            Self::join(&state, &start, commands);
        }
    }

    /// Does what a clicked button of the lobby does: its join plays the chosen session, and its
    /// back goes back to the main menu; a disabled button does nothing.
    fn click(
        click: On<'_, '_, PointerClick>,
        controls: Query<'_, '_, (&LobbyControl, Has<InteractionDisabled>)>,
        state: Res<'_, LobbyState>,
        start: JoinStart<'_>,
        mut screen: ResMut<'_, ShellScreen>,
        commands: Commands<'_, '_>,
    ) {
        if click.button != PointerButton::Primary {
            return;
        }
        match controls.get(click.entity) {
            Ok((LobbyControl::Join, false)) => Self::join(&state, &start, commands),
            Ok((LobbyControl::Back, false)) => *screen = ShellScreen::MainMenu,
            _ => {}
        }
    }

    /// Plays the chosen session, if the lobby still lists it.
    fn join(state: &LobbyState, start: &JoinStart<'_>, mut commands: Commands<'_, '_>) {
        let Some(listing) = state.chosen.and_then(|key| state.listings.get(key)) else {
            return;
        };
        if let Some(played) = start.program.play(join_line(listing, &start.args)) {
            commands.insert_resource(played);
        }
    }
}

impl LobbyState {
    /// The lobby of the mode of `mode`'s fingerprint, reading `relays` by `clock`, none listed.
    pub(crate) fn new(relays: Vec<RelayUrl>, mode: PackageFingerprint, clock: UnixClock) -> Self {
        Self {
            relays,
            mode,
            clock,
            reader: None,
            read: Vec::new(),
            listings: LobbyListings::default(),
            rows: Vec::new(),
            chosen: None,
        }
    }
}

impl LobbyWindows<'_, '_> {
    /// Shows the sessions `state` lists, those a player may take a free slot of first, then by
    /// their maps' shown names, each a row of its map's name and its players of its slots; the
    /// chosen one kept chosen while it is listed, the join disabled while none is.
    fn show(&mut self, state: &mut LobbyState, maps: &ShellMaps) {
        let mut listed: Vec<(&ServerListing, &str)> = (state.listings.listed())
            .map(|listing| {
                let map = maps.named(&listing.fields().map);
                (
                    listing,
                    map.expect("a listing taken is of a map the shell holds")
                        .shown
                        .as_str(),
                )
            })
            .collect();
        listed.sort_by(|(a, a_map), (b, b_map)| {
            (!joinable(a), *a_map, ListingKey::of(a)).cmp(&(
                !joinable(b),
                *b_map,
                ListingKey::of(b),
            ))
        });
        state.rows.clear();
        state
            .rows
            .extend(listed.iter().map(|(listing, _)| ListingKey::of(listing)));
        let blanks = self.binding.columns.saturating_sub(2);
        let rows: ListRows = (listed.iter())
            .map(|&(listing, map)| {
                let fields = listing.fields();
                let color = if joinable(listing) {
                    Color::WHITE
                } else {
                    UNJOINABLE
                };
                let cell = |text: String| ListCell { text, color };
                let players = format!(
                    "{}/{}",
                    fields.player_slots - fields.open,
                    fields.player_slots
                );
                if self.binding.columns == 1 {
                    return ListRow::from([cell(format!("{map} {players}"))]);
                }
                let blank = std::iter::repeat_with(|| cell(String::new())).take(blanks);
                [cell(map.to_owned())]
                    .into_iter()
                    .chain(blank)
                    .chain([cell(players)])
                    .collect()
            })
            .collect();
        let chosen = (state.chosen).and_then(|key| state.rows.iter().position(|&row| row == key));
        if chosen.is_none() {
            state.chosen = None;
        }
        let list = self
            .layout
            .window(self.binding.window(LobbyControl::Sessions));
        let rows = match chosen {
            Some(place) => rows.chosen_at(place),
            None => rows,
        };
        self.commands.entity(list).insert(rows);
        self.disable_join(chosen.is_none());
    }

    /// Disables the join, or enables it.
    fn disable_join(&mut self, disabled: bool) {
        let join = self.layout.window(self.binding.window(LobbyControl::Join));
        let was = self.disabled.get(join).expect("a window is drawn");
        if disabled && !was {
            self.commands.entity(join).insert(InteractionDisabled);
        } else if was && !disabled {
            self.commands.entity(join).remove::<InteractionDisabled>();
        }
    }
}

/// Whether a player may take a free slot of the session `listing` lists: it waits for its
/// players, and one of its slots is open.
fn joinable(listing: &ServerListing) -> bool {
    let fields = listing.fields();
    fields.phase == ListingPhase::Waiting && fields.open > 0
}

/// The command line of the client's own program that joins the session `listing` lists as the
/// player of the shell's data directory, by its key there, so a player who joins again takes
/// their slot back.
fn join_line(listing: &ServerListing, shell: &ShellArgs) -> Vec<OsString> {
    let fields = listing.fields();
    let key = ClientLayout::at(shell.data.clone()).key_file();
    let mut line: Vec<OsString> = vec!["join".into(), "--data".into(), shell.data.clone().into()];
    line.extend(["--key".into(), key.into()]);
    line.extend(["--map".into(), fields.map.to_string().into()]);
    line.push(shell.mode.clone().into());
    line.extend(
        [
            fields.address.to_string(),
            fields.tls_key.to_string(),
            listing.server_key().to_string(),
            fields.tick_hz.to_string(),
        ]
        .map(OsString::from),
    );
    line
}

#[cfg(test)]
mod tests;
