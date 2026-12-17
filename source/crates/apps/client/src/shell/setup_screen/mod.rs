use bevy::app::{App, Plugin, Startup, Update};
use bevy::asset::AssetServer;
use bevy::camera::visibility::Visibility;
use bevy::color::Color;
use bevy::ecs::change_detection::DetectChangesMut;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::ecs::query::{Added, Has};
use bevy::ecs::schedule::common_conditions::{resource_added, resource_changed, resource_exists};
use bevy::ecs::schedule::{IntoScheduleConfigs, SystemCondition};
use bevy::ecs::system::{Commands, Query, Res, ResMut, SystemParam};
use bevy::picking::events::PointerClick;
use bevy::picking::pointer::PointerButton;
use bevy::ui::widget::{ImageNode, Text};
use bevy::ui::{Checked, InteractionDisabled, Node, Val, ZIndex};
use bevy::ui_widgets::ValueChange;
use campfire_client_files::OptionValues;
use campfire_values::TextId;

use crate::command_line::ShellArgs;
use crate::shell::ShellMode;
use crate::shell::match_process::{MatchProcess, MatchProgram};
use crate::shell::setup_binding::{BoundLayout, MapWindows, SetupBinding, SetupControl};
use crate::shell::setup_state::SetupState;
use crate::shell::shell_maps::{ShellMap, ShellMaps};
use crate::shell::shell_screen::ShellScreen;
use crate::window_layouts::drawn_layout::DrawnLayout;
use crate::window_layouts::drawn_window::DrawnWindow;
use crate::window_layouts::layout_sources::LayoutSources;
use crate::window_layouts::list_rows::{ListCell, ListRow, ListRows};
use crate::window_layouts::row_chosen::RowChosen;
use crate::window_layouts::row_taken::RowTaken;

/// The shell's setup of a match, of a mode whose shell file gives one: its slots, its options and
/// its map, each set by its window, and the match its start button starts, which plays in a
/// process of its own (02-engine-core.md, The shell file binds the match setup; 02-engine-core.md,
/// A match is the shell's child process).
#[derive(Debug)]
pub(crate) struct SetupScreenPlugin;

/// The root of the setup's own layout, or of its map list's, which shows over it.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SetupRoot {
    Setup,
    MapList,
}

/// The node a window draws its map's picture in, on the window's entity.
#[derive(Component, Debug, Clone, Copy)]
struct MapPicture(Entity);

/// What the screen shows itself by: its layouts' windows, their texts, their places and their
/// looks.
#[derive(SystemParam)]
struct SetupWrites<'w, 's> {
    layouts: Query<'w, 's, (&'static mut DrawnLayout, &'static SetupRoot, Entity)>,
    windows: Query<'w, 's, &'static mut DrawnWindow>,
    pictures: Query<'w, 's, &'static MapPicture>,
    nodes: Query<'w, 's, (&'static mut Node, &'static mut ImageNode)>,
    texts: Query<'w, 's, &'static mut Text>,
    shown: Query<'w, 's, &'static mut Visibility>,
    disabled: Query<'w, 's, Has<InteractionDisabled>>,
    rows: Query<'w, 's, &'static ListRows>,
}

/// What the screen shows: its binding, its maps and what is set up.
#[derive(SystemParam)]
struct SetupReads<'w> {
    binding: Res<'w, SetupBinding>,
    maps: Res<'w, ShellMaps>,
    state: Res<'w, SetupState>,
    screen: Res<'w, ShellScreen>,
    mode: Res<'w, ShellMode>,
    assets: Res<'w, AssetServer>,
}

/// What a click on the setup reads to start its match.
#[derive(SystemParam)]
struct MatchStart<'w> {
    program: Res<'w, MatchProgram>,
    args: Res<'w, ShellArgs>,
}

impl Plugin for SetupScreenPlugin {
    fn build(&self, app: &mut App) {
        let changed = resource_changed::<SetupState>.or_eager(resource_changed::<ShellScreen>);
        app.add_systems(Startup, Self::open);
        app.add_systems(
            Update,
            (
                Self::bind,
                Self::show.run_if(changed),
                MatchProcess::hide_window.run_if(resource_added::<MatchProcess>),
                MatchProcess::await_end.run_if(resource_exists::<MatchProcess>),
            )
                .chain(),
        );
        app.add_observer(Self::choose);
        app.add_observer(Self::check);
        app.add_observer(Self::take);
        app.add_observer(Self::click);
    }
}

impl SetupScreenPlugin {
    /// Spawns the setup and its map list, hidden until the main menu opens them, the list over
    /// the setup.
    fn open(
        binding: Res<'_, SetupBinding>,
        mode: Res<'_, ShellMode>,
        assets: Res<'_, AssetServer>,
        mut commands: Commands<'_, '_>,
    ) {
        let sources = mode.layout_sources(&assets);
        for (bound, root, over) in [
            (&binding.setup, SetupRoot::Setup, 0),
            (&binding.map_list, SetupRoot::MapList, 1),
        ] {
            let entity = DrawnLayout::spawn(&mut commands, &bound.layout, sources);
            (commands.entity(entity)).insert((root, ZIndex(over), Visibility::Hidden));
        }
    }

    /// Gives each window of the setup what it sets and its rows as its layout spawns, and each
    /// preview the node of its map's picture.
    fn bind(
        layouts: Query<'_, '_, (&DrawnLayout, &SetupRoot), Added<DrawnLayout>>,
        windows: Query<'_, '_, &DrawnWindow>,
        reads: SetupReads<'_>,
        mut commands: Commands<'_, '_>,
    ) {
        for (layout, root) in &layouts {
            let bound = root.of(&reads.binding);
            for control in &bound.controls {
                let mut window = commands.entity(layout.window(control.window));
                window.insert(control.control);
                if let Some(rows) = reads.rows(control.control) {
                    window.insert(rows);
                }
                if let SetupControl::Option(at) = control.control
                    && reads.state.options[at] == 1
                    && matches!(
                        reads.binding.fields.options[at].values,
                        OptionValues::Check { .. }
                    )
                {
                    window.insert(Checked);
                }
            }
            let preview = layout.window(bound.map.preview);
            let drawn = windows.get(preview).expect("a layout's window is drawn");
            let picture = drawn.add_picture(&mut commands, preview);
            commands.entity(preview).insert(MapPicture(picture));
            if *root == SetupRoot::MapList
                && let Some(source) = reads.binding.source
            {
                commands.entity(layout.window(source)).insert(Checked);
            }
        }
    }

    /// Shows the screen and what is set up, as either changes: the setup with its map, its starts
    /// numbered by their players' slots, each pick's rows of the values its slot may take, its
    /// windows that set nothing now disabled; and the map list, while it shows, with its selected
    /// map.
    fn show(
        reads: SetupReads<'_>,
        mut writes: SetupWrites<'_, '_>,
        mut commands: Commands<'_, '_>,
    ) {
        let (setting_up, listed) = match *reads.screen {
            ShellScreen::MainMenu | ShellScreen::Options => (false, None),
            ShellScreen::Setup { listed } => (true, listed),
        };
        let binding = &*reads.binding;
        let state = &*reads.state;
        let sources = reads.mode.layout_sources(&reads.assets);
        let map = reads.maps.at(state.map);
        for (mut layout, &root, entity) in &mut writes.layouts {
            let shows = match root {
                SetupRoot::Setup => setting_up,
                SetupRoot::MapList => listed.is_some(),
            };
            let mut shown = writes.shown.get_mut(entity).expect("a layout is a node");
            shown.set_if_neq(shown_if(shows));
            let bound = root.of(binding);
            let (drawn, holder): (&ShellMap, &dyn Fn(usize) -> Option<usize>) = match root {
                SetupRoot::Setup => (map, &|start| state.holder(start)),
                SetupRoot::MapList => {
                    let Some(listed) = listed else {
                        continue;
                    };
                    (reads.maps.at(listed), &|_| None)
                }
            };
            let mut parts = MapParts {
                windows: &mut writes.windows,
                pictures: &writes.pictures,
                nodes: &mut writes.nodes,
                texts: &mut writes.texts,
                shown: &mut writes.shown,
            };
            parts.draw(&mut layout, &bound.map, drawn, holder, sources);
            if root == SetupRoot::MapList {
                continue;
            }
            parts.write(layout.window(binding.map_name), &map.shown);
            for &covered in &binding.covers {
                let window = layout.window(covered);
                let mut shown = parts.shown.get_mut(window).expect("a window is a node");
                shown.set_if_neq(shown_if(listed.is_none()));
            }
            for control in &bound.controls {
                let window = layout.window(control.window);
                if let SetupControl::Pick { .. } = control.control
                    && let Some(rows) = reads.rows(control.control)
                    && writes.rows.get(window).ok() != Some(&rows)
                {
                    commands.entity(window).insert(rows);
                }
                let disabled = reads.disables(control.control, listed.is_some());
                let was = writes.disabled.get(window).expect("a window is drawn");
                if disabled && !was {
                    commands.entity(window).insert(InteractionDisabled);
                } else if was && !disabled {
                    commands.entity(window).remove::<InteractionDisabled>();
                }
            }
        }
    }

    /// Takes the row the player chose of one of the setup's lists.
    fn choose(
        chosen: On<'_, '_, RowChosen>,
        controls: Query<'_, '_, &SetupControl>,
        binding: Res<'_, SetupBinding>,
        mut state: ResMut<'_, SetupState>,
        mut screen: ResMut<'_, ShellScreen>,
    ) {
        let Ok(&control) = controls.get(chosen.entity) else {
            return;
        };
        // The first row of a pick and of a team is the one that picks none.
        let picked = chosen.place.checked_sub(1);
        match control {
            SetupControl::Player(slot) => state.set_player(&binding.fields, slot, chosen.place),
            SetupControl::Pick { slot, pick } => {
                let holders = binding.picks[pick].holders;
                let value = picked.map(|row| {
                    let mut offered = state.offered(&binding.fields, holders, slot, pick);
                    offered
                        .nth(row)
                        .expect("a chosen row is of an offered value")
                });
                state.slots[slot].picks[pick] = value;
            }
            SetupControl::Team(slot) => state.slots[slot].team = picked,
            SetupControl::Option(at) => state.options[at] = chosen.place,
            SetupControl::Maps => {
                *screen = ShellScreen::Setup {
                    listed: Some(chosen.place),
                };
            }
            SetupControl::Start(_)
            | SetupControl::OpenMaps
            | SetupControl::AcceptMap
            | SetupControl::CancelMap
            | SetupControl::Begin
            | SetupControl::Back => unreachable!("a button has no row"),
        }
    }

    /// Takes an option's value as its check box is checked or not.
    fn check(
        change: On<'_, '_, ValueChange<bool>>,
        controls: Query<'_, '_, &SetupControl>,
        mut state: ResMut<'_, SetupState>,
    ) {
        if let Ok(&SetupControl::Option(at)) = controls.get(change.source) {
            state.options[at] = usize::from(change.value);
        }
    }

    /// Takes a map double-clicked in the map list.
    fn take(
        taken: On<'_, '_, RowTaken>,
        controls: Query<'_, '_, &SetupControl>,
        state: ResMut<'_, SetupState>,
        screen: ResMut<'_, ShellScreen>,
    ) {
        if controls.get(taken.entity) == Ok(&SetupControl::Maps) {
            Self::accept(state, screen);
        }
    }

    /// Takes the map selected in the map list, which closes.
    fn accept(mut state: ResMut<'_, SetupState>, mut screen: ResMut<'_, ShellScreen>) {
        if let ShellScreen::Setup { listed: Some(map) } = *screen {
            state.set_map(map);
            *screen = ShellScreen::Setup { listed: None };
        }
    }

    /// Does what a clicked button of the setup does; a secondary click frees a start alone, and a
    /// disabled button does nothing.
    fn click(
        click: On<'_, '_, PointerClick>,
        controls: Query<'_, '_, (&SetupControl, Has<InteractionDisabled>)>,
        (binding, maps, start): (Res<'_, SetupBinding>, Res<'_, ShellMaps>, MatchStart<'_>),
        mut state: ResMut<'_, SetupState>,
        mut screen: ResMut<'_, ShellScreen>,
        mut commands: Commands<'_, '_>,
    ) {
        let Ok((&control, false)) = controls.get(click.entity) else {
            return;
        };
        match (control, click.button) {
            (SetupControl::Start(at), PointerButton::Primary) => {
                state.pass_start(&binding.fields, at);
            }
            (SetupControl::Start(at), PointerButton::Secondary) => state.free_start(at),
            (SetupControl::OpenMaps, PointerButton::Primary) => {
                let listed = Some(state.map);
                *screen = ShellScreen::Setup { listed };
            }
            (SetupControl::AcceptMap, PointerButton::Primary) => Self::accept(state, screen),
            (SetupControl::CancelMap, PointerButton::Primary) => {
                *screen = ShellScreen::Setup { listed: None };
            }
            (SetupControl::Back, PointerButton::Primary) => *screen = ShellScreen::MainMenu,
            (SetupControl::Begin, PointerButton::Primary) => {
                let map = &maps.at(state.map).name;
                let line = state.command_line(&binding.fields, map, &start.args);
                if let Some(played) = start.program.play(line) {
                    commands.insert_resource(played);
                }
            }
            _ => {}
        }
    }
}

impl SetupRoot {
    /// The layout of `binding` it is the root of.
    const fn of(self, binding: &SetupBinding) -> &BoundLayout {
        match self {
            Self::Setup => &binding.setup,
            Self::MapList => &binding.map_list,
        }
    }
}

impl SetupReads<'_> {
    /// The rows of the list that sets `control`, the one set up chosen; none for a window of no
    /// list.
    fn rows(&self, control: SetupControl) -> Option<ListRows> {
        let fields = &self.binding.fields;
        let sources = self.mode.layout_sources(&self.assets);
        let row = |id: &TextId| ListRow::from([cell(sources.text(id))]);
        let (rows, chosen): (ListRows, usize) = match control {
            SetupControl::Player(slot) => {
                let rows = fields.players.iter().map(|player| row(&player.text));
                (rows.collect(), self.state.slots[slot].player)
            }
            SetupControl::Pick { slot, pick } => {
                let (rows_of, bound) = (&fields.picks[pick], &self.binding.picks[pick]);
                let held = self.state.slots[slot].picks[pick];
                let offered = self.state.offered(fields, bound.holders, slot, pick);
                let mut chosen = 0;
                let mut rows = vec![row(&rows_of.unpicked)];
                for (at, value) in offered.enumerate() {
                    if held == Some(value) {
                        chosen = at + 1;
                    }
                    rows.push(ListRow::from([ListCell {
                        text: sources.text(&rows_of.values[value].text),
                        color: bound.colors[value],
                    }]));
                }
                (rows.into_iter().collect(), chosen)
            }
            SetupControl::Team(slot) => {
                let teams = &fields.teams;
                let named = teams.teams.iter().map(|team| &team.text);
                let rows = [&teams.unpicked].into_iter().chain(named).map(row);
                let picked = self.state.slots[slot].team;
                (rows.collect(), picked.map_or(0, |at| at + 1))
            }
            SetupControl::Option(at) => {
                let OptionValues::Rows(values) = &fields.options[at].values else {
                    return None;
                };
                let rows = values.iter().map(|value| row(&value.text));
                (rows.collect(), self.state.options[at])
            }
            SetupControl::Maps => {
                let blanks = self.binding.list_columns - 1;
                let rows = self.maps.iter().map(|map| {
                    let blank = std::iter::repeat_with(|| cell(String::new()));
                    (blank.take(blanks).chain([cell(map.shown.clone())])).collect::<ListRow>()
                });
                (rows.collect(), self.state.map)
            }
            SetupControl::Start(_)
            | SetupControl::OpenMaps
            | SetupControl::AcceptMap
            | SetupControl::CancelMap
            | SetupControl::Begin
            | SetupControl::Back => return None,
        };
        Some(rows.chosen_at(chosen))
    }

    /// Whether the window of `control` sets nothing now: the pick and the team of a slot of no
    /// player; the match's start, for more players than its map's starts; and the start and the
    /// way back while the map list shows, `listing`.
    fn disables(&self, control: SetupControl, listing: bool) -> bool {
        let fields = &self.binding.fields;
        match control {
            SetupControl::Pick { slot, .. } | SetupControl::Team(slot) => {
                !self.state.holds(fields, slot)
            }
            SetupControl::Begin => {
                let map = self.maps.at(self.state.map);
                listing || self.state.players(fields) > map.preview.starts().len()
            }
            SetupControl::Back => listing,
            _ => false,
        }
    }
}

/// What a map draws in: its preview's and its starts' windows, the node of its picture, and their
/// texts.
#[derive(Debug)]
struct MapParts<'a, 'w, 's> {
    windows: &'a mut Query<'w, 's, &'static mut DrawnWindow>,
    pictures: &'a Query<'w, 's, &'static MapPicture>,
    nodes: &'a mut Query<'w, 's, (&'static mut Node, &'static mut ImageNode)>,
    texts: &'a mut Query<'w, 's, &'static mut Text>,
    shown: &'a mut Query<'w, 's, &'static mut Visibility>,
}

impl MapParts<'_, '_, '_> {
    /// Draws `map` in the windows `places` of `layout`: its picture in its preview, as large as
    /// fits in the map's shape and centered; and the button of each of its starts centered on its
    /// place there, of the number of the slot `holder` gives, the others hidden.
    fn draw(
        &mut self,
        layout: &mut DrawnLayout,
        places: &MapWindows,
        map: &ShellMap,
        holder: &dyn Fn(usize) -> Option<usize>,
        sources: LayoutSources<'_>,
    ) {
        let window = layout.window(places.preview);
        let frame = (self.windows.get(window))
            .expect("a layout's window is drawn")
            .frame();
        let fitted = FittedMap::of([frame.width, frame.height], map);
        let MapPicture(picture) = *(self.pictures.get(window)).expect("a preview has its picture");
        let (mut node, mut image) = (self.nodes.get_mut(picture)).expect("a picture is an image");
        let percent = |length: f32, whole: f32| Val::Percent(length / whole * 100.0);
        node.left = percent(fitted.left, frame.width);
        node.top = percent(fitted.top, frame.height);
        node.width = percent(fitted.width, frame.width);
        node.height = percent(fitted.height, frame.height);
        let drawn = map.preview.picture();
        if let Some(path) = drawn {
            let next = sources.picture(path);
            if image.image != next.image {
                *image = next;
            }
        }
        self.show(picture, drawn.is_some());
        let starts = map.preview.starts();
        for (at, &place) in places.starts.iter().enumerate() {
            let window = layout.window(place);
            self.show(window, at < starts.len());
            let Some(&[x, y]) = starts.get(at) else {
                continue;
            };
            let mut button = (self.windows.get_mut(window)).expect("a layout's window is drawn");
            let size = button.frame();
            button.move_to(
                fitted.left + x * fitted.width - size.width / 2.0,
                fitted.top + y * fitted.height - size.height / 2.0,
            );
            let number = holder(at).map_or_else(String::new, |slot| (slot + 1).to_string());
            self.write(window, &number);
        }
        layout.refit();
    }

    fn show(&mut self, window: Entity, shows: bool) {
        let mut shown = self.shown.get_mut(window).expect("a window is a node");
        shown.set_if_neq(shown_if(shows));
    }

    /// Writes `line` as the text of `window`, if it has one.
    fn write(&mut self, window: Entity, line: &str) {
        let drawn = self.windows.get(window).expect("a window is drawn");
        if let Some(text) = drawn.text()
            && let Ok(mut shown) = self.texts.get_mut(text.entity)
            && shown.0 != line
        {
            line.clone_into(&mut shown.0);
        }
    }
}

/// Where a map's picture stands in its preview, in the layout's pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
struct FittedMap {
    left: f32,
    top: f32,
    width: f32,
    height: f32,
}

impl FittedMap {
    /// The picture of `map` as large as fits in a window of `size` in the map's shape, centered.
    fn of(size: [f32; 2], map: &ShellMap) -> Self {
        let [map_width, map_height] = map.preview.size().map(|edge| edge.get() as f32);
        let scale = (size[0] / map_width).min(size[1] / map_height);
        let (width, height) = (map_width * scale, map_height * scale);
        Self {
            left: (size[0] - width) / 2.0,
            top: (size[1] - height) / 2.0,
            width,
            height,
        }
    }
}

/// A cell of `text`, white, as the original's setup writes its rows.
const fn cell(text: String) -> ListCell {
    ListCell {
        text,
        color: Color::WHITE,
    }
}

const fn shown_if(shows: bool) -> Visibility {
    if shows {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    }
}

#[cfg(test)]
mod tests;
