use std::ffi::OsString;
use std::num::NonZeroUsize;
use std::time::Duration;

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
use bevy::ecs::schedule::common_conditions::{resource_changed, resource_exists};
use bevy::ecs::system::{Commands, Query, Res, ResMut, Single, SystemParam};
use bevy::picking::events::PointerClick;
use bevy::picking::pointer::PointerButton;
use bevy::time::{Real, Time};
use bevy::ui::InteractionDisabled;
use campfire_common::{ErrorReport, PackageFingerprint};
use campfire_host::{ClientLayout, Os};
use campfire_protocol::{
    ChatText, ListingPhase, ListingTag, LobbyLine, LobbyPresence, MainKey, NostrEvent, NostrWriter,
    PlayerName, PresenceFields, PresenceState, RelayUrl, ServerListing, Signer, SlotHolder,
    TrimmedTextError,
};
use campfire_relays::{MOST_RELAYS, NostrFilter, RelayReader, RelayWriter, TagFilter};
use tracing::warn;

use crate::command_line::ShellArgs;
use crate::player_settings::settings_file::SettingsFile;
use crate::shell::ShellMode;
use crate::shell::lobby_binding::{LobbyBinding, LobbyControl};
use crate::shell::lobby_lines::LobbyLines;
use crate::shell::lobby_listings::{ListingKey, ListingOffer, LobbyListings};
use crate::shell::lobby_people::LobbyPeople;
use crate::shell::lobby_screen::line_entry::LineEntry;
use crate::shell::lobby_screen::name_entry::NameEntry;
use crate::shell::match_process::{MatchProcess, MatchProgram};
use crate::shell::setup_binding::SetupBinding;
use crate::shell::setup_state::{SetupPlay, SetupState};
use crate::shell::shell_maps::ShellMaps;
use crate::shell::shell_screen::ShellScreen;
use crate::shell::shell_settings::ShellSettings;
use crate::window_layouts::drawn_layout::DrawnLayout;
use crate::window_layouts::list_rows::{ListCell, ListRow, ListRows};
use crate::window_layouts::row_chosen::RowChosen;
use crate::window_layouts::row_taken::RowTaken;
use crate::window_layouts::window_lines::WindowLines;

mod line_entry;
mod name_entry;

/// The shell's lobby, of a mode whose shell file gives one: the sessions of the mode its servers
/// list on the player's relays, the players in its lobby and their chat, read while it shows, and
/// its join, which plays the chosen one in a process of its own (12-client.md, The lobby is a
/// screen of the shell; 12-client.md, A match is the shell's child process; 12-client.md,
/// One subscription reads the lobby).
#[derive(Debug)]
pub(crate) struct LobbyScreenPlugin;

/// What the lobby lists: the player's relays, a reader of them while it shows, and a writer to
/// them once it showed; the listings, the presences and the lines it took; the sessions in the
/// order of its rows, and the one chosen; the player's key, their last presence, and whether
/// their name changed since; and what changed that the lobby has not shown.
#[derive(Resource, Debug)]
pub(crate) struct LobbyState {
    relays: Vec<RelayUrl>,
    mode: PackageFingerprint,
    os: Os,
    main: Signer,
    reader: Option<RelayReader>,
    writer: Option<RelayWriter>,
    /// The events the reader gave that the lobby has not checked, which the reader gives more of
    /// once they are all checked, so they are no more than it holds.
    read: Vec<NostrEvent>,
    listings: LobbyListings,
    people: LobbyPeople,
    lines: LobbyLines,
    rows: Vec<ListingKey>,
    chosen: Option<ListingKey>,
    presence: Option<OwnPresence>,
    renamed: bool,
    changed: LobbyChanges,
}

/// The player's last presence: when it was signed, in Unix seconds, and whether it said they are
/// in the lobby.
#[derive(Debug, Clone, Copy)]
struct OwnPresence {
    signed_at: u64,
    state: PresenceState,
}

/// What of the lobby changed: its sessions, its players, or its lines.
#[derive(Debug, Default, Clone, Copy)]
struct LobbyChanges {
    sessions: bool,
    people: bool,
    lines: bool,
}

/// What a lobby opens with: the player's relays, the fingerprint of the mode whose sessions it
/// lists, its clock and its random bytes, and the player's key.
#[derive(Debug)]
pub(crate) struct ShellLobbySetup {
    pub(crate) relays: Vec<RelayUrl>,
    pub(crate) mode: PackageFingerprint,
    pub(crate) os: Os,
    pub(crate) main: Signer,
}

/// The lobby's root.
#[derive(Component, Debug)]
struct LobbyRoot;

/// What the lobby shows its sessions by: its binding, its layout's windows, their texts and
/// whether they show, and whether its join is disabled.
#[derive(SystemParam)]
struct LobbyWindows<'w, 's> {
    binding: Res<'w, LobbyBinding>,
    layout: Single<'w, 's, &'static DrawnLayout, With<LobbyRoot>>,
    lines: WindowLines<'w, 's>,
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
        // A lobby reads and writes to every relay a player names.
        const {
            assert!(SettingsFile::MOST_RELAYS <= MOST_RELAYS);
        };
        app.add_systems(Startup, Self::open);
        app.add_systems(
            Update,
            (
                (Self::bind, NameEntry::home, LineEntry::home).chain(),
                NameEntry::take.run_if(resource_exists::<NameEntry>),
                LineEntry::enter.run_if(resource_exists::<LineEntry>),
                Self::show.run_if(resource_changed::<ShellScreen>),
                Self::follow,
            )
                .chain(),
        );
        app.add_observer(NameEntry::clear);
        app.add_observer(LineEntry::click);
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
    /// and the player's presence there signed as here, again each minute and as their name
    /// changes, and as gone once it closes; takes the listings, the presences and the lines they
    /// give, a frame's most, drops those that expired, and shows what changed, or all as the lobby
    /// opens (05-protocol-spec.md, Presence is an addressable event).
    fn follow(
        (screen, process): (Res<'_, ShellScreen>, Option<Res<'_, MatchProcess>>),
        (maps, settings, time): (
            Res<'_, ShellMaps>,
            Res<'_, ShellSettings>,
            Res<'_, Time<Real>>,
        ),
        mut state: ResMut<'_, LobbyState>,
        mut windows: LobbyWindows<'_, '_>,
    ) {
        let now = state.os.clock.unix_now();
        if *screen != ShellScreen::Lobby || process.is_some() {
            if state.reader.is_some() {
                state.reader = None;
            }
            if state
                .presence
                .is_some_and(|last| last.state == PresenceState::Here)
            {
                state.sign(PresenceState::Gone, &settings.file, now);
            }
            return;
        }
        let state = &mut *state;
        if let Some(failure) = state.writer.as_ref().and_then(RelayWriter::take_failure) {
            let report = ErrorReport::of(&failure);
            warn!(error = %report, "the player's presence or line is not on every relay");
        }
        state.attend(&settings.file, now);
        let reader = state.reader.get_or_insert_with(|| {
            let mode = TagFilter::new(ListingTag::Mode.name(), vec![state.mode.to_string()]);
            let filter = NostrFilter {
                kinds: vec![ServerListing::KIND, LobbyPresence::KIND, LobbyLine::KIND],
                tags: vec![mode],
            };
            RelayReader::start(state.relays.clone(), &filter, state.os.entropy)
        });
        if state.read.is_empty() {
            reader.drain(&mut state.read);
        }
        let offer = ListingOffer {
            mode: state.mode,
            maps: &maps,
        };
        state.check(offer, time.elapsed(), now);
        state.changed.sessions |= state.listings.expire(now);
        state.changed.people |= state.people.expire(now);
        let LobbyChanges {
            sessions,
            people,
            lines,
        } = std::mem::take(&mut state.changed);
        let opened = screen.is_changed();
        if sessions || opened {
            windows.show(state, &maps);
        }
        if people || opened {
            windows.show_people(state, now);
        }
        if lines || people || opened {
            windows.show_lines(state);
        }
    }

    /// Chooses the session of the row the player chose, which the join then plays.
    fn choose(
        chosen: On<'_, '_, RowChosen>,
        controls: Query<'_, '_, &LobbyControl>,
        maps: Res<'_, ShellMaps>,
        mut state: ResMut<'_, LobbyState>,
        mut windows: LobbyWindows<'_, '_>,
    ) {
        if controls.get(chosen.entity) != Ok(&LobbyControl::Sessions) {
            return;
        }
        state.chosen = Some(state.rows[chosen.place]);
        windows.disable_join(false);
        windows.show_session(&state, &maps);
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

    /// Does what a clicked button of the lobby does: its join plays the chosen session, its back
    /// goes back to the main menu, and its host opens the setup of a session to host, which a
    /// shell whose lobby hosts holds; a disabled button does nothing.
    fn click(
        click: On<'_, '_, PointerClick>,
        controls: Query<'_, '_, (&LobbyControl, Has<InteractionDisabled>)>,
        state: Res<'_, LobbyState>,
        start: JoinStart<'_>,
        (mut screen, setup, binding): (
            ResMut<'_, ShellScreen>,
            Option<ResMut<'_, SetupState>>,
            Option<Res<'_, SetupBinding>>,
        ),
        commands: Commands<'_, '_>,
    ) {
        if click.button != PointerButton::Primary {
            return;
        }
        match controls.get(click.entity) {
            Ok((LobbyControl::Join, false)) => Self::join(&state, &start, commands),
            Ok((LobbyControl::Back, false)) => *screen = ShellScreen::MainMenu,
            Ok((LobbyControl::Host, false)) => {
                let (Some(mut setup), Some(binding)) = (setup, binding) else {
                    unreachable!("a shell whose lobby hosts holds a setup");
                };
                setup.open_to(&binding.fields, SetupPlay::Host);
                *screen = ShellScreen::Setup { listed: None };
            }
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
    /// The lobby `setup` gives, none listed.
    pub(crate) fn new(setup: ShellLobbySetup) -> Self {
        let ShellLobbySetup {
            relays,
            mode,
            os,
            main,
        } = setup;
        Self {
            relays,
            mode,
            os,
            main,
            reader: None,
            writer: None,
            read: Vec::new(),
            listings: LobbyListings::default(),
            people: LobbyPeople::default(),
            lines: LobbyLines::default(),
            rows: Vec::new(),
            chosen: None,
            presence: None,
            renamed: false,
            changed: LobbyChanges::default(),
        }
    }
}

impl LobbyState {
    /// The most events a frame checks: a signature's check takes tens of microseconds, so a frame
    /// checks no more than a millisecond's (12-client.md, One subscription reads the lobby).
    const MOST_CHECKED: usize = 16;

    /// How long after the player's presence the lobby signs it again, in seconds: half its
    /// lifetime, so one lost does not drop them.
    const RENEW_S: u64 = LobbyPresence::LIFETIME_S / 2;

    /// The most events the writer keeps unsent: the lines a player may say, paced, while a relay
    /// takes the longest it waits for, and a presence.
    const MOST_WRITTEN: NonZeroUsize = NonZeroUsize::new(
        (RelayWriter::WAIT.as_millis() / LobbyLines::TALK_INTERVAL.as_millis()) as usize + 1,
    )
    .unwrap();

    /// Checks the first `MOST_CHECKED` events read, removed, in the order the relays gave them,
    /// so the lines show in the order they came, and takes each listing `offer` takes, presence
    /// and line of the lobby's mode, at `now`, in Unix seconds, `heard_at` in the shell's real
    /// time; an event of another kind or that is none is dropped.
    fn check(&mut self, offer: ListingOffer<'_>, heard_at: Duration, now: u64) {
        let checked = self.read.len().min(Self::MOST_CHECKED);
        for event in self.read.drain(..checked) {
            let changes = &mut self.changed;
            match event.kind() {
                ServerListing::KIND => {
                    if let Ok(listing) = ServerListing::from_event(event) {
                        changes.sessions |= self.listings.take(listing, offer, now);
                    }
                }
                LobbyPresence::KIND => {
                    if let Ok(presence) = LobbyPresence::from_event(event) {
                        changes.people |= self.people.take(presence, self.mode, now);
                    }
                }
                LobbyLine::KIND => {
                    if let Ok(line) = LobbyLine::from_event(event) {
                        changes.lines |= self.lines.take(line, self.mode, heard_at);
                    }
                }
                _ => {}
            }
        }
    }

    /// Signs the player's presence as here, of their name in `settings`, at `now`, in Unix
    /// seconds: as the lobby opens, once their name changed in a second after the last, as a relay
    /// keeps of two of one second the one of the lower id, and once the last is due to be
    /// renewed.
    fn attend(&mut self, settings: &SettingsFile, now: u64) {
        let due = self.presence.is_none_or(|last| match last.state {
            PresenceState::Gone => true,
            PresenceState::Here => {
                (self.renamed && now > last.signed_at) || now >= last.signed_at + Self::RENEW_S
            }
        });
        if due {
            self.sign(PresenceState::Here, settings, now);
        }
    }

    /// Signs the player's presence `state`, of their name in `settings`, at `now`, in Unix
    /// seconds, or a second after the last, when that is later, as the lobby closes or opens in
    /// the second of the last; hands it to the writer, and takes it, so it shows at once.
    fn sign(&mut self, state: PresenceState, settings: &SettingsFile, now: u64) {
        let created_at = self
            .presence
            .map_or(now, |last| now.max(last.signed_at + 1));
        let fields = PresenceFields {
            mode: self.mode,
            state,
            name: settings.name().cloned(),
        };
        let presence = LobbyPresence::sign(&self.main, &fields, created_at);
        self.writer().give(presence.event().clone());
        self.changed.people |= self.people.take(presence, self.mode, now);
        self.presence = Some(OwnPresence {
            signed_at: created_at,
            state,
        });
        self.renamed = false;
    }

    /// The writer to the player's relays, started as the lobby first writes.
    fn writer(&mut self) -> &RelayWriter {
        (self.writer).get_or_insert_with(|| {
            RelayWriter::start(self.relays.clone(), Self::MOST_WRITTEN, self.os.entropy)
        })
    }

    /// Says `text` in the lobby, as a line of the player's heard at `heard_at`, in the shell's real
    /// time, which shows at once; whether the entry then empties: one empty says nothing, and one
    /// of a control character, or within `TALK_INTERVAL` of their last, is kept.
    fn say(&mut self, text: &str, heard_at: Duration) -> bool {
        let text = match ChatText::new(text) {
            Ok(text) => text,
            Err(TrimmedTextError::Empty) => return true,
            Err(refused) => {
                warn!(error = %ErrorReport::of(&refused), "the player's line is refused");
                return false;
            }
        };
        let line = LobbyLine::sign(&self.main, self.mode, &text, self.os.clock.unix_now());
        let event = line.event().clone();
        if !self.lines.take(line, self.mode, heard_at) {
            return false;
        }
        self.writer().give(event);
        self.changed.lines = true;
        true
    }

    /// The name the player shows as: their own, or their key's.
    fn name(&self, settings: &SettingsFile) -> PlayerName {
        (settings.name().cloned()).unwrap_or_else(|| self.key_name())
    }

    /// The name of the player's key.
    fn key_name(&self) -> PlayerName {
        PlayerName::of_key(&MainKey::new(self.main.public_key().to_bytes()))
    }

    /// Takes `text` as the player's name, writing the settings when it changes, which their
    /// presence then says: none for one empty or their key's own. Whether it took it: one of a
    /// control character is refused, the name kept.
    fn take_name(&mut self, text: &str, settings: &mut ShellSettings) -> bool {
        let name = match PlayerName::new(text) {
            Ok(name) if name == self.key_name() => None,
            Ok(name) => Some(name),
            Err(TrimmedTextError::Empty) => None,
            Err(refused) => {
                warn!(error = %ErrorReport::of(&refused), "the player's name is refused");
                return false;
            }
        };
        if settings.file.name() != name.as_ref() {
            settings.file.set_name(name);
            settings.write("the lobby");
            self.renamed = true;
        }
        true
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
        let columns = self.binding.columns(LobbyControl::Sessions);
        let blanks = columns.saturating_sub(2);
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
                if columns == 1 {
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
        let list = self.layout.window(
            self.binding
                .window(LobbyControl::Sessions)
                .expect("a lobby lists"),
        );
        let rows = match chosen {
            Some(place) => rows.chosen_at(place),
            None => rows,
        };
        self.commands.entity(list).insert(rows);
        self.disable_join(chosen.is_none());
        self.show_session(state, maps);
    }

    /// Shows the chosen session, as Zero Hour's game info shows it: its host, the first player
    /// it names, by their name; its map's; and its players in the order of their slots, a player
    /// by their name and a bot by the name its row of the setup shows, in white, a bot the setup
    /// offers no row of not shown, as the game shows no row of an AI it names no text of; all
    /// hidden while none is chosen (05-protocol-spec.md, A listing names its players).
    fn show_session(&mut self, state: &LobbyState, maps: &ShellMaps) {
        let Some(window) = self.binding.window(LobbyControl::Session) else {
            return;
        };
        let window = self.layout.window(window);
        let Some(listing) = state.chosen.and_then(|key| state.listings.get(key)) else {
            self.lines.show(window, Visibility::Hidden);
            return;
        };
        self.lines.show(window, Visibility::Inherited);
        let fields = listing.fields();
        let binding = &*self.binding;
        let shown = |holder: &SlotHolder| match holder {
            SlotHolder::Player { main, name } => {
                let name = name.clone().unwrap_or_else(|| PlayerName::of_key(main));
                Some(name.to_string())
            }
            SlotHolder::Bot { name } => (name.as_ref())
                .and_then(|name| binding.bot_shown(name))
                .map(str::to_owned),
        };
        let host = (fields.roster.iter())
            .find(|listed| matches!(listed.holder, SlotHolder::Player { .. }))
            .and_then(|listed| shown(&listed.holder))
            .unwrap_or_default();
        let map = maps.named(&fields.map);
        let map = map.expect("a listing taken is of a map the shell holds");
        for (control, text) in [
            (LobbyControl::SessionHost, host.as_str()),
            (LobbyControl::SessionMap, map.shown.as_str()),
        ] {
            let at = binding
                .window(control)
                .expect("a session's texts are bound");
            self.lines.write(self.layout.window(at), text, Color::WHITE);
        }
        let blanks = binding.columns(LobbyControl::SessionPlayers) - 1;
        let rows: ListRows = (fields.roster.iter())
            .filter_map(|listed| shown(&listed.holder))
            .map(|text| {
                let blank = std::iter::repeat_with(|| white(String::new())).take(blanks);
                blank.chain([white(text)]).collect()
            })
            .collect();
        let players =
            (binding.window(LobbyControl::SessionPlayers)).expect("a session's players are bound");
        let players = self.layout.window(players);
        self.commands.entity(players).insert(rows);
    }

    /// Shows the players in the lobby at `now`, in Unix seconds, by their names, then their keys.
    fn show_people(&mut self, state: &LobbyState, now: u64) {
        let Some(place) = self.binding.window(LobbyControl::Players) else {
            return;
        };
        let mut here: Vec<(PlayerName, &MainKey)> = (state.people.here(now))
            .map(|presence| (state.people.name_of(presence.author()), presence.author()))
            .collect();
        here.sort_unstable_by(|(a, a_key), (b, b_key)| {
            (a.as_str(), a_key).cmp(&(b.as_str(), b_key))
        });
        let rows: ListRows = (here.into_iter())
            .map(|(name, _)| ListRow::from([white(name.to_string())]))
            .collect();
        let list = self.layout.window(place);
        self.commands.entity(list).insert(rows);
    }

    /// Shows the lines of the lobby's chat, the oldest first, each `[name] text` by its author's
    /// name, as Zero Hour's lobby shows a line.
    fn show_lines(&mut self, state: &LobbyState) {
        let Some(place) = self.binding.window(LobbyControl::Lines) else {
            return;
        };
        let rows: ListRows = (state.lines.iter())
            .map(|line| {
                let name = state.people.name_of(line.author());
                ListRow::from([white(format!("[{name}] {}", line.text()))])
            })
            .collect();
        let list = self.layout.window(place);
        self.commands.entity(list).insert(rows);
    }

    /// Disables the join, or enables it.
    fn disable_join(&mut self, disabled: bool) {
        let join = (self.binding.window(LobbyControl::Join)).expect("a lobby joins");
        let join = self.layout.window(join);
        let was = self.disabled.get(join).expect("a window is drawn");
        if disabled && !was {
            self.commands.entity(join).insert(InteractionDisabled);
        } else if was && !disabled {
            self.commands.entity(join).remove::<InteractionDisabled>();
        }
    }
}

/// A cell of `text` in white.
const fn white(text: String) -> ListCell {
    ListCell {
        text,
        color: Color::WHITE,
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
