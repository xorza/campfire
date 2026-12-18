use std::collections::BTreeMap;

use campfire_client_files::{
    LayoutFile, NamedRow, OptionValues, SetupMap, SetupMapList, SetupMenu, SetupMenuFields,
    SetupOption, SetupPick, SetupPlayer, SetupSeat, SetupSlot, SetupTeams, ValueRow,
};
use campfire_common::DeclaredName;
use campfire_values::{Scalar, TextId};

use crate::zero_hour::archive_path::ArchivePath;
use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::format::ini::multiplayer_ini::MoneyChoices;
use crate::zero_hour::rules::archive_layout::ArchiveLayout;
use crate::zero_hour::rules::rules_names;
use crate::zero_hour::rules::shell_layouts::ShellLayouts;
use crate::zero_hour::stages::color_choice::ColorChoice;
use crate::zero_hour::stages::layout_import::{self, LayoutImport};
use crate::zero_hour::stages::limit_import::LimitImport;
use crate::zero_hour::stages::skirmish_start::{FactionStart, SkirmishStart, StartPlaces};
use crate::zero_hour::types::import_team::{ImportTeam, SLOTS};

/// What the skirmish's setup picks of, as the mode offers it: its factions, its colors, its
/// choices of starting money, and its limits.
#[derive(Debug, Clone, Copy)]
pub(crate) struct SetupSources<'a> {
    pub(crate) start: &'a SkirmishStart,
    pub(crate) colors: &'a ColorChoice,
    pub(crate) money: &'a MoneyChoices,
    pub(crate) limits: &'a LimitImport,
}

/// The skirmish's setup and its two layouts, by their names (09-zero-hour.md, Zero Hour's skirmish
/// setup is its own).
#[derive(Debug)]
pub(crate) struct SetupImport {
    pub(super) layouts: BTreeMap<DeclaredName, LayoutFile>,
    pub(super) setup: SetupMenu,
}

/// The teams a slot of the setup may take, `Team:1` to `Team:4`.
const TEAMS: u8 = 4;

/// The windows of the setup the engine holds nothing of, which draw disabled.
const DISABLED: [&str; 2] = ["SliderGameSpeed", "TextEntryPlayerName"];

/// The windows of the player's career, which the engine keeps no record of, hidden.
const CAREER: [&str; 8] = [
    "StaticTextLosses",
    "StaticTextLossesValue",
    "StaticTextWins",
    "StaticTextWinsValue",
    "StaticTextStreak",
    "StaticTextStreakValue",
    "StaticTextBestStreak",
    "StaticTextBestStreakValue",
];

/// The windows of the setup the map list stands over, and those of each slot.
const COVERED: [&str; 7] = [
    "MapWindow",
    "StaticTextTeam",
    "StaticTextFaction",
    "StaticTextColor",
    "TextEntryMapDisplay",
    "ButtonSelectMap",
    "StaticTextMapPreview",
];
const COVERED_BY_SLOT: [&str; 3] = ["ComboBoxTeam", "ComboBoxColor", "ComboBoxPlayerTemplate"];

/// The radio button of the user's own maps, which no import holds.
const USER_MAPS: &str = "RadioButtonUserMaps";

impl SetupImport {
    /// The setup of `layouts` that picks of `sources`, the text of each row among `import`'s.
    pub(super) fn convert<F: Fn(&str) -> Option<ArchivePath>>(
        layouts: &ShellLayouts,
        sources: SetupSources<'_>,
        import: &mut LayoutImport<'_, F>,
    ) -> Result<Self, ZeroHourError> {
        let declared = |name: &str| DeclaredName::new(name).expect("a name the import gives");
        let mut setup = layouts.setup.clone();
        let mut map_list = layouts.map_list.clone();
        for own in DISABLED {
            setup.own_window(own)?.status.enabled = false;
        }
        for own in CAREER {
            setup.own_window(own)?.status.hidden = true;
        }
        map_list.own_window(USER_MAPS)?.status.enabled = false;
        let limit = "CheckboxLimitSuperweapons";
        if !sources.limits.optioned() {
            setup.own_window(limit)?.status.enabled = false;
        }
        let slots = (0..SLOTS)
            .map(|slot| -> Result<SetupSlot, ZeroHourError> {
                let mut window = |own: &str| Self::named(&mut setup, &format!("{own}{slot}"));
                Ok(SetupSlot {
                    player: (slot > 0).then(|| window("ComboBoxPlayer")).transpose()?,
                    picks: vec![window("ComboBoxPlayerTemplate")?, window("ComboBoxColor")?],
                    team: window("ComboBoxTeam")?,
                })
            })
            .collect::<Result<_, _>>()?;
        let mut options = vec![SetupOption {
            option: declared(rules_names::START_MONEY),
            window: Self::named(&mut setup, "ComboBoxStartingCash")?,
            values: OptionValues::Rows(Self::money(sources.money, import)),
        }];
        if sources.limits.optioned() {
            options.push(SetupOption {
                option: declared(LimitImport::SUPERWEAPONS),
                window: Self::named(&mut setup, limit)?,
                values: OptionValues::Check {
                    unchecked: Scalar::Int(0),
                    checked: Scalar::Int(1),
                },
            });
        }
        let mut covers = COVERED.map(str::to_owned).to_vec();
        for own in COVERED_BY_SLOT {
            covers.extend((0..SLOTS).map(|slot| format!("{own}{slot}")));
        }
        let covers = (covers.iter())
            .map(|own| Self::named(&mut setup, own))
            .collect::<Result<_, _>>()?;
        let [layout, list_layout] = ["skirmish", "skirmish_maps"].map(declared);
        let fields = SetupMenuFields {
            layout: layout.clone(),
            start: Self::named(&mut setup, "ButtonStart")?,
            back: Self::named(&mut setup, "ButtonBack")?,
            slots,
            players: Self::players(import),
            picks: vec![
                Self::factions(sources.start, import),
                sources.colors.setup(import),
            ],
            teams: Self::teams(import),
            options,
            map: SetupMap {
                name: Self::named(&mut setup, "TextEntryMapDisplay")?,
                open: Self::named(&mut setup, "ButtonSelectMap")?,
                preview: Self::named(&mut setup, "MapWindow")?,
                choice: StartPlaces::choice(),
                values: StartPlaces::values(),
                starts: Self::starts(&mut setup)?,
            },
            map_list: SetupMapList {
                layout: list_layout.clone(),
                list: Self::named(&mut map_list, "ListboxMap")?,
                source: Some(Self::named(&mut map_list, "RadioButtonSystemMaps")?),
                preview: Self::named(&mut map_list, "WinMapPreview")?,
                starts: Self::starts(&mut map_list)?,
                accept: Self::named(&mut map_list, "ButtonOK")?,
                back: Self::named(&mut map_list, "ButtonBack")?,
                covers,
            },
        };
        let layouts = BTreeMap::from([
            (layout, import.layout(&setup)?),
            (list_layout, import.layout(&map_list)?),
        ]);
        Ok(Self {
            layouts,
            setup: SetupMenu::new(fields)?,
        })
    }

    /// What another slot's player may be: a player who joins, of a slot left open, none, of one
    /// closed, or the skirmish AI at each of its levels (09-zero-hour.md, Three levels;
    /// 02-engine-core.md, A host's Open waits for a player).
    fn players<F: Fn(&str) -> Option<ArchivePath>>(
        import: &mut LayoutImport<'_, F>,
    ) -> Vec<SetupPlayer> {
        let bot = |at: usize| {
            let name = DeclaredName::new(rules_names::LEVELS[at]).expect("a bot the import names");
            SetupSeat::Bot(name)
        };
        [
            ("open", "GUI:Open", SetupSeat::Open),
            ("closed", "GUI:Closed", SetupSeat::Closed),
            ("easy", "GUI:EasyAI", bot(0)),
            ("medium", "GUI:MediumAI", bot(1)),
            ("hard", "GUI:HardAI", bot(2)),
        ]
        .map(|(id, label, seat)| SetupPlayer {
            text: import.row_text(Self::text_id(&format!("player-{id}")), label),
            seat,
        })
        .into()
    }

    /// The rows of the mode's factions, in their order, each of its side's name, or its own with
    /// none, past the one drawn at random.
    pub(crate) fn factions<F: Fn(&str) -> Option<ArchivePath>>(
        start: &SkirmishStart,
        import: &mut LayoutImport<'_, F>,
    ) -> SetupPick {
        let mut row = |id: &str, side: &str| {
            import.row_text(
                Self::text_id(&format!("faction-{id}")),
                &format!("SIDE:{side}"),
            )
        };
        let values = (start.open())
            .map(|faction| {
                let own = faction.name.as_str();
                NamedRow {
                    name: faction.name.clone(),
                    text: row(own, faction.side.as_deref().unwrap_or(own)),
                }
            })
            .collect();
        SetupPick {
            choice: FactionStart::choice(),
            unpicked: import.row_text(Self::text_id("random"), "GUI:Random"),
            values,
        }
    }

    /// The rows of the teams a slot may take, the mode's first `TEAMS`, past the one of none.
    fn teams<F: Fn(&str) -> Option<ArchivePath>>(import: &mut LayoutImport<'_, F>) -> SetupTeams {
        let mut row = |team: u8| {
            import.row_text(
                Self::text_id(&format!("team-{team}")),
                &format!("Team:{team}"),
            )
        };
        SetupTeams {
            unpicked: row(0),
            teams: (1..=TEAMS)
                .map(|team| NamedRow {
                    name: ImportTeam::Player(team).name(),
                    text: row(team),
                })
                .collect(),
        }
    }

    /// The rows of the starting money of `money`, each written as `GUI:StartingMoneyFormat`
    /// gives it.
    fn money<F: Fn(&str) -> Option<ArchivePath>>(
        money: &MoneyChoices,
        import: &mut LayoutImport<'_, F>,
    ) -> Vec<ValueRow> {
        let format = (import.strings.get("GUI:StartingMoneyFormat")).unwrap_or("$%u");
        (money.values.iter())
            .map(|value| {
                let id = Self::text_id(&format!("money-{value}"));
                let text = format.replace("%u", &value.to_string());
                import.texts.insert(id.to_string(), text.into());
                ValueRow {
                    value: Scalar::Int(i64::from(*value)),
                    text: id,
                }
            })
            .collect()
    }

    /// The id of the text of the setup's row `row`.
    fn text_id(row: &str) -> TextId {
        TextId::new(&format!("setup-{row}")).expect("a row's id is of letters, digits, `-` and `_`")
    }

    /// The buttons of `layout`'s starts, in the starts' order.
    fn starts(layout: &mut ArchiveLayout) -> Result<Vec<DeclaredName>, ZeroHourError> {
        (0..SLOTS)
            .map(|start| Self::named(layout, &format!("ButtonMapStartPosition{start}")))
            .collect()
    }

    /// The name in the converted layout of the window of `layout` of the own name `own`; an error
    /// when it lacks it.
    fn named(layout: &mut ArchiveLayout, own: &str) -> Result<DeclaredName, ZeroHourError> {
        layout.own_window(own)?;
        Ok(layout_import::window_name(own).expect("a setup's window is named"))
    }
}
