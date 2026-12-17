use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::resource::Resource;
use campfire_client_files::{
    ColorsFile, LayoutFile, NamedRow, OptionValues, SetupMenu, SetupMenuFields, WindowKind,
};
use campfire_common::DeclaredName;
use campfire_mode::ModeData;
use campfire_package::ModeRead;
use campfire_values::Scalar;

use crate::error::{SetupBindError, ShellLoadError};
use crate::layout_bind_error::LayoutBindError;
use crate::shell::pick_holders::PickHolders;
use crate::shell::setup_state::SetupState;
use crate::shell::shell_binding::ShellBinding;
use crate::shell::shell_file;

/// The mode's setup of a match bound to its two layouts and to what the mode offers: its fields;
/// what the mode offers of each pick; the windows of the setup's own layout and of its map list's;
/// and the value of each option a session of no pick takes, each found once, as the shell opens
/// (shell.md, The shell file binds the match setup).
#[derive(Resource, Debug)]
pub(crate) struct SetupBinding {
    pub(crate) fields: SetupMenuFields,
    pub(crate) picks: Vec<BoundPick>,
    pub(crate) setup: BoundLayout,
    /// The place of the map's name among the setup's windows, and of those the map list covers.
    pub(crate) map_name: usize,
    pub(crate) covers: Vec<usize>,
    pub(crate) map_list: BoundLayout,
    /// How many columns the map list has, the last its maps' names'.
    pub(crate) list_columns: usize,
    /// The place of the map list's radio button of its maps' source, if it has one.
    pub(crate) source: Option<usize>,
    pub(crate) defaults: Vec<Scalar>,
}

/// What the mode offers of a pick of the setup: how many slots may hold one value, and the color
/// each value's row draws in, the player's color of its value where its choice is the mode's
/// choice of colors, else white (shell.md, A slot picks its color).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BoundPick {
    pub(crate) holders: PickHolders,
    pub(crate) colors: Vec<Color>,
}

/// A layout of the setup: its windows, each button of no action disabled; those the player sets
/// the match up by; and those that show a map.
#[derive(Debug)]
pub(crate) struct BoundLayout {
    pub(crate) layout: LayoutFile,
    pub(crate) controls: Vec<BoundControl>,
    pub(crate) map: MapWindows,
}

/// A window the player sets the match up by: its place in its layout, and what it sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BoundControl {
    pub(crate) window: usize,
    pub(crate) control: SetupControl,
}

/// The places of the windows that show a map: its preview's, and each of its starts', its
/// preview's children.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct MapWindows {
    pub(crate) preview: usize,
    pub(crate) starts: Vec<usize>,
}

/// What a window of the setup sets, on its entity: the player or the team of the slot at a place,
/// or its pick at a place; the option at a place; the start at a place; the map, by the list it opens, which the
/// list's rows, its accept and its cancel close; the start of the match; or the way back to the
/// main menu.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SetupControl {
    Player(usize),
    Pick { slot: usize, pick: usize },
    Team(usize),
    Option(usize),
    Start(usize),
    OpenMaps,
    Maps,
    AcceptMap,
    CancelMap,
    Begin,
    Back,
}

/// The kinds a setup's windows are of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Button,
    CheckBox,
    ComboBox,
    ListBox,
    RadioButton,
}

/// The windows of a layout as a setup finds them by name.
#[derive(Debug, Clone, Copy)]
struct Places<'a> {
    name: &'a DeclaredName,
    layout: &'a LayoutFile,
}

impl SetupBinding {
    /// The setup `setup` of `mode`, its layouts `layout` and `list_layout`; an error for a window
    /// a layout lacks or holds of another kind, for a bot, a choice, a value, a team or an option
    /// the mode does not offer, and for a colors file that does not read.
    pub(crate) fn bind(
        setup: &SetupMenu,
        layout: &LayoutFile,
        list_layout: &LayoutFile,
        mode: &ModeRead,
    ) -> Result<Self, ShellLoadError> {
        let fields = setup.fields().clone();
        Self::offered(&fields, mode)?;
        let files = &mode.mode().package.files;
        let colors: Option<ColorsFile> = shell_file::read_if_held(files, &ColorsFile::path())?;
        let picks = Self::bound_picks(&fields, mode.data(), colors.as_ref());
        let defaults = Self::defaults(&fields, mode.data())?;
        let windows = Places {
            name: &fields.layout,
            layout,
        };
        let map = &fields.map;
        let list = &fields.map_list;
        let list_windows = Places {
            name: &list.layout,
            layout: list_layout,
        };
        let mut controls = Self::slot_controls(&fields, windows)?;
        for (at, option) in fields.options.iter().enumerate() {
            let kind = match &option.values {
                OptionValues::Rows(_) => Kind::ComboBox,
                OptionValues::Check { .. } => Kind::CheckBox,
            };
            let window = windows.of(&option.window, kind)?;
            controls.push(SetupControl::Option(at).at(window));
        }
        let starts = windows.all(&map.starts, Kind::Button)?;
        let of_starts =
            (starts.iter().enumerate()).map(|(at, &window)| SetupControl::Start(at).at(window));
        controls.extend(of_starts);
        for (window, control) in [
            (&map.open, SetupControl::OpenMaps),
            (&fields.start, SetupControl::Begin),
            (&fields.back, SetupControl::Back),
        ] {
            controls.push(control.at(windows.of(window, Kind::Button)?));
        }
        let list_window = list_windows.of(&list.list, Kind::ListBox)?;
        let WindowKind::ListBox(rows) = &list_layout.windows()[list_window].kind else {
            unreachable!("the map list was found a list box");
        };
        let list_columns = rows.columns.len();
        let list_controls = vec![
            SetupControl::Maps.at(list_window),
            SetupControl::AcceptMap.at(list_windows.of(&list.accept, Kind::Button)?),
            SetupControl::CancelMap.at(list_windows.of(&list.back, Kind::Button)?),
        ];
        let list_map = MapWindows {
            preview: list_windows.place(&list.preview)?,
            starts: list_windows.all(&list.starts, Kind::Button)?,
        };
        let setup_map = MapWindows {
            preview: windows.place(&map.preview)?,
            starts,
        };
        Ok(Self {
            map_name: windows.place(&map.name)?,
            covers: (list.covers.iter())
                .map(|window| windows.place(window))
                .collect::<Result<_, _>>()?,
            source: (list.source.as_ref())
                .map(|window| list_windows.of(window, Kind::RadioButton))
                .transpose()?,
            list_columns,
            defaults,
            picks,
            setup: BoundLayout::new(layout, controls, setup_map),
            map_list: BoundLayout::new(list_layout, list_controls, list_map),
            fields,
        })
    }

    /// The windows of each slot of `fields`.
    fn slot_controls(
        fields: &SetupMenuFields,
        windows: Places<'_>,
    ) -> Result<Vec<BoundControl>, LayoutBindError> {
        let mut controls = Vec::with_capacity((2 + fields.picks.len()) * fields.slots.len());
        for (at, slot) in fields.slots.iter().enumerate() {
            if let Some(player) = &slot.player {
                let window = windows.of(player, Kind::ComboBox)?;
                controls.push(SetupControl::Player(at).at(window));
            }
            for (pick, window) in slot.picks.iter().enumerate() {
                let window = windows.of(window, Kind::ComboBox)?;
                controls.push(SetupControl::Pick { slot: at, pick }.at(window));
            }
            let team = windows.of(&slot.team, Kind::ComboBox)?;
            controls.push(SetupControl::Team(at).at(team));
        }
        Ok(controls)
    }

    /// Whether `mode` offers each bot, each choice's value and each team `fields` picks of; the
    /// first it does not is the error.
    fn offered(fields: &SetupMenuFields, mode: &ModeRead) -> Result<(), SetupBindError> {
        let mut bots = fields.players.iter().filter_map(|row| row.bot.as_ref());
        if let Some(bot) = bots.find(|bot| !mode.has_bot(bot)) {
            return Err(SetupBindError::Bot(bot.clone()));
        }
        let data = mode.data();
        for pick in &fields.picks {
            let values = pick.values.iter().map(|row| &row.name);
            Self::values_offered(data, &pick.choice, values)?;
        }
        Self::values_offered(data, &fields.map.choice, &fields.map.values)?;
        let team = |row: &&NamedRow| !data.teams.contains_key(&row.name);
        match fields.teams.teams.iter().find(team) {
            Some(row) => Err(SetupBindError::Team(row.name.clone())),
            None => Ok(()),
        }
    }

    /// Whether the choice `choice` of `data` offers each of `values`.
    /// What `data` offers of each of the picks of `fields`, which `values_offered` checked, their
    /// rows in the players' colors of `colors` where it gives them.
    fn bound_picks(
        fields: &SetupMenuFields,
        data: &ModeData,
        colors: Option<&ColorsFile>,
    ) -> Vec<BoundPick> {
        let players = colors.and_then(ColorsFile::players);
        (fields.picks.iter())
            .map(|pick| {
                let colored = players.filter(|players| players.choice == pick.choice);
                let color = |value: &DeclaredName| {
                    let rgb = colored.and_then(|players| players.values.get(value));
                    rgb.map_or(Color::WHITE, |&[r, g, b]| Color::srgb_u8(r, g, b))
                };
                BoundPick {
                    holders: if data.choices[&pick.choice].unique {
                        PickHolders::One
                    } else {
                        PickHolders::Many
                    },
                    colors: pick.values.iter().map(|row| color(&row.name)).collect(),
                }
            })
            .collect()
    }

    fn values_offered<'a>(
        data: &ModeData,
        choice: &DeclaredName,
        values: impl IntoIterator<Item = &'a DeclaredName>,
    ) -> Result<(), SetupBindError> {
        let offered =
            (data.choices.get(choice)).ok_or_else(|| SetupBindError::Choice(choice.clone()))?;
        match (values.into_iter()).find(|value| !offered.values.contains(value)) {
            Some(value) => Err(SetupBindError::Value {
                choice: choice.clone(),
                value: value.clone(),
            }),
            None => Ok(()),
        }
    }

    /// The value a session of no pick takes of each option of `fields`; an error for one `data`
    /// does not offer, of a value it does not take, or of no row.
    fn defaults(fields: &SetupMenuFields, data: &ModeData) -> Result<Vec<Scalar>, SetupBindError> {
        (fields.options.iter())
            .map(|option| {
                let name = &option.option;
                let offered =
                    (data.options.get(name)).ok_or_else(|| SetupBindError::Option(name.clone()))?;
                let values: Vec<Scalar> = match &option.values {
                    OptionValues::Rows(rows) => rows.iter().map(|row| row.value).collect(),
                    OptionValues::Check { unchecked, checked } => vec![*unchecked, *checked],
                };
                if values.is_empty() {
                    return Err(SetupBindError::NoRow(name.clone()));
                }
                match values
                    .iter()
                    .find(|value| !offered.values().contains(value))
                {
                    Some(&value) => Err(SetupBindError::OptionValue {
                        option: name.clone(),
                        value,
                    }),
                    None => Ok(SetupState::default_of(offered)),
                }
            })
            .collect()
    }
}

impl BoundLayout {
    /// `layout` of `controls` and the map's windows `map`, each of its other buttons disabled.
    fn new(layout: &LayoutFile, controls: Vec<BoundControl>, map: MapWindows) -> Self {
        let acts =
            |at: usize| controls.iter().any(|bound| bound.window == at) || map.starts.contains(&at);
        Self {
            layout: ShellBinding::disabled_but(layout, acts),
            controls,
            map,
        }
    }
}

impl SetupControl {
    /// The control of the window at `window` of its layout.
    const fn at(self, window: usize) -> BoundControl {
        BoundControl {
            window,
            control: self,
        }
    }
}

impl Kind {
    const fn of(kind: &WindowKind) -> Option<Self> {
        match kind {
            WindowKind::Button => Some(Self::Button),
            WindowKind::CheckBox(_) => Some(Self::CheckBox),
            WindowKind::ComboBox(_) => Some(Self::ComboBox),
            WindowKind::ListBox(_) => Some(Self::ListBox),
            WindowKind::RadioButton(_) => Some(Self::RadioButton),
            WindowKind::Plain | WindowKind::Slider(_) | WindowKind::EntryField(_) => None,
        }
    }

    const fn name(self) -> &'static str {
        match self {
            Self::Button => "button",
            Self::CheckBox => "check box",
            Self::ComboBox => "combo box",
            Self::ListBox => "list box",
            Self::RadioButton => "radio button",
        }
    }
}

impl Places<'_> {
    /// The place of the window `window`, of any kind.
    fn place(self, window: &DeclaredName) -> Result<usize, LayoutBindError> {
        (self.layout.place_of(window.as_str())).ok_or_else(|| LayoutBindError::NoWindow {
            layout: self.name.clone(),
            window: window.clone(),
        })
    }

    /// The place of the window `window` of the kind `kind`.
    fn of(self, window: &DeclaredName, kind: Kind) -> Result<usize, LayoutBindError> {
        let place = self.place(window)?;
        if Kind::of(&self.layout.windows()[place].kind) != Some(kind) {
            return Err(LayoutBindError::Kind {
                layout: self.name.clone(),
                window: window.clone(),
                kind: kind.name(),
            });
        }
        Ok(place)
    }

    /// The places of the windows `windows`, each of the kind `kind`.
    fn all(self, windows: &[DeclaredName], kind: Kind) -> Result<Vec<usize>, LayoutBindError> {
        windows.iter().map(|window| self.of(window, kind)).collect()
    }
}

#[cfg(test)]
pub(crate) mod samples {
    use std::num::NonZeroU16;

    use campfire_client_files::{
        ByState, CheckBox, ComboBox, LayoutFile, LayoutWindow, ListBox, PixelRect, RadioButton,
        SetupMenu, SetupMenuFields, TextAlign, TextColor, WindowDraw, WindowKind, WindowText,
    };
    use campfire_common::DeclaredName;
    use campfire_package::ModeRead;
    use campfire_test_packages::TestMode;

    use crate::shell::setup_binding::SetupBinding;

    /// A list of `columns`, no look and no scroll bar.
    fn list(columns: &[u8]) -> ListBox {
        ListBox {
            selected: ByState::default(),
            columns: columns.to_vec(),
            rows_top: 0,
            row_gap: 0,
            scroll_bar: None,
        }
    }

    /// The windows of a layout of 800 by 600, each under its root, a name and a kind each.
    #[derive(Debug)]
    struct Windows(Vec<LayoutWindow>);

    impl Windows {
        fn new(root: &str) -> Self {
            let mut windows = Self(Vec::new());
            windows.add(&DeclaredName::new(root).unwrap(), None, WindowKind::Plain);
            windows
        }

        /// Adds the window `name` of the kind `kind` under the one at `parent`; gives its place.
        fn add(&mut self, name: &DeclaredName, parent: Option<u16>, kind: WindowKind) -> u16 {
            let color = TextColor {
                color: [255; 4],
                shadow: [0; 4],
            };
            let rect = match kind {
                WindowKind::Plain => PixelRect::new(100, 100, 300, 200),
                _ => PixelRect::new(100, 100, 120, 110),
            };
            self.0.push(LayoutWindow {
                name: Some(name.clone()),
                parent,
                rect: rect.unwrap(),
                kind,
                draws: ByState::default(),
                text: Some(WindowText {
                    id: None,
                    size: 10.0,
                    align: TextAlign::Left(5),
                    shadow_offset: [1, 1],
                    colors: ByState {
                        enabled: color,
                        disabled: color,
                        hilite: color,
                    },
                }),
                hidden: false,
                disabled: false,
            });
            u16::try_from(self.0.len() - 1).unwrap()
        }

        fn layout(self) -> LayoutFile {
            let size = [800, 600].map(|edge| NonZeroU16::new(edge).unwrap());
            LayoutFile::new(size, self.0).unwrap()
        }
    }

    /// The setup's two layouts of `setup`: a window of each kind the setup binds, 20 by 10, the
    /// preview of 200 by 100 and its starts under it.
    pub(crate) fn layouts(setup: &SetupMenuFields) -> [LayoutFile; 2] {
        let combo = || {
            WindowKind::ComboBox(Box::new(ComboBox {
                edit: ByState::default(),
                button: ByState::default(),
                button_width: 5,
                list: list(&[100]),
                list_draws: ByState::default(),
                most_shown: NonZeroU16::new(4).unwrap(),
            }))
        };
        let check = || {
            WindowKind::CheckBox(Box::new(CheckBox {
                unchecked: ByState::default(),
                checked: ByState::default(),
                inset: 1,
            }))
        };
        let root = Some(0);
        let mut windows = Windows::new("root");
        for button in [&setup.start, &setup.back, &setup.map.open] {
            windows.add(button, root, WindowKind::Button);
        }
        for slot in &setup.slots {
            for name in (slot.player.iter()).chain(&slot.picks).chain([&slot.team]) {
                windows.add(name, root, combo());
            }
        }
        windows.add(&setup.options[0].window, root, combo());
        windows.add(&setup.options[1].window, root, check());
        windows.add(&setup.map.name, root, WindowKind::Plain);
        let preview = windows.add(&setup.map.preview, root, WindowKind::Plain);
        for start in &setup.map.starts {
            windows.add(start, Some(preview), WindowKind::Button);
        }
        let maps = &setup.map_list;
        let mut listed = Windows::new("list_root");
        listed.add(
            &maps.list,
            root,
            WindowKind::ListBox(Box::new(list(&[5, 95]))),
        );
        let radio = RadioButton {
            group: 1,
            checked: WindowDraw::None,
        };
        let source = maps.source.as_ref().unwrap();
        listed.add(source, root, WindowKind::RadioButton(Box::new(radio)));
        for button in [&maps.accept, &maps.back] {
            listed.add(button, root, WindowKind::Button);
        }
        let preview = listed.add(&maps.preview, root, WindowKind::Plain);
        for start in &maps.starts {
            listed.add(start, Some(preview), WindowKind::Button);
        }
        [windows.layout(), listed.layout()]
    }

    /// The skirmish mode of the test packages, which offers what the sample's setup picks of.
    pub(crate) fn mode() -> ModeRead {
        TestMode::Skirmish.packages().read()
    }

    impl SetupBinding {
        pub(crate) fn sample() -> Self {
            let setup = SetupMenu::new(SetupMenu::sample_fields()).unwrap();
            let [layout, list_layout] = layouts(setup.fields());
            Self::bind(&setup, &layout, &list_layout, &mode()).unwrap()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::setup_binding::samples::{layouts, mode};

    fn name(text: &str) -> DeclaredName {
        DeclaredName::new(text).unwrap()
    }

    #[test]
    fn a_setup_binds_its_windows_and_what_the_mode_offers() {
        let bound = SetupBinding::sample();
        // Each of three slots' two picks and team, two players', two options', three starts' and
        // the three buttons'.
        assert_eq!(bound.setup.controls.len(), 9 + 2 + 2 + 3 + 3);
        // A faction any slots may share, in white; a color one slot's, each row in its color of
        // the mode's colors file.
        let srgb = |[r, g, b]: [u8; 3]| Color::srgb_u8(r, g, b);
        assert_eq!(
            bound.picks,
            [
                BoundPick {
                    holders: PickHolders::Many,
                    colors: vec![Color::WHITE; 2],
                },
                BoundPick {
                    holders: PickHolders::One,
                    colors: [[221, 226, 13], [255, 0, 0], [67, 104, 254]]
                        .map(srgb)
                        .into(),
                },
            ]
        );
        assert_eq!(bound.map_list.controls.len(), 3);
        assert_eq!(bound.list_columns, 2);
        // The mode's defaults: 100 of money, and no limit.
        assert_eq!(bound.defaults, [Scalar::Int(100), Scalar::Int(0)]);
        let mode = mode();
        let refused = |change: fn(&mut SetupMenuFields)| {
            let mut fields = SetupMenu::sample_fields();
            let [layout, list_layout] = layouts(&fields);
            change(&mut fields);
            let setup = SetupMenu::new(fields).unwrap();
            match SetupBinding::bind(&setup, &layout, &list_layout, &mode).unwrap_err() {
                ShellLoadError::Bind(error) => Err(error),
                ShellLoadError::Setup(error) => Ok(error),
                other => panic!("a setup refuses a window or a pick: {other:?}"),
            }
        };
        assert_eq!(
            refused(|fields| fields.start = name("nowhere")),
            Err(LayoutBindError::NoWindow {
                layout: name("setup"),
                window: name("nowhere"),
            })
        );
        assert_eq!(
            refused(|fields| std::mem::swap(&mut fields.start, &mut fields.options[1].window)),
            Err(LayoutBindError::Kind {
                layout: name("setup"),
                window: name("start"),
                kind: "check box",
            })
        );
        assert_eq!(
            refused(|fields| fields.players[1].bot = Some(name("lost"))),
            Ok(SetupBindError::Bot(name("lost")))
        );
        assert_eq!(
            refused(|fields| fields.picks[1].choice = name("lost")),
            Ok(SetupBindError::Choice(name("lost")))
        );
        assert_eq!(
            refused(|fields| fields.map.values[2] = name("place_9")),
            Ok(SetupBindError::Value {
                choice: name("start_place"),
                value: name("place_9"),
            })
        );
        assert_eq!(
            refused(|fields| fields.teams.teams[0].name = name("lost")),
            Ok(SetupBindError::Team(name("lost")))
        );
        assert_eq!(
            refused(|fields| fields.options[0].option = name("lost")),
            Ok(SetupBindError::Option(name("lost")))
        );
        assert_eq!(
            refused(|fields| {
                let checked = Scalar::Int(2);
                let unchecked = Scalar::Int(0);
                fields.options[1].values = OptionValues::Check { unchecked, checked };
            }),
            Ok(SetupBindError::OptionValue {
                option: name("limit"),
                value: Scalar::Int(2),
            })
        );
        assert_eq!(
            refused(|fields| fields.options[0].values = OptionValues::Rows(Vec::new())),
            Ok(SetupBindError::NoRow(name("start_money")))
        );
    }
}
