use campfire_common::DeclaredName;
use campfire_values::{Scalar, TextId};
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};

use crate::error::SetupMenuError;

/// The shell's setup of a match: its layout; the windows of each player slot, the first the
/// player's own; what another player slot's player may be; the rows of the choices, the team and
/// the options a slot or the match picks; the windows of its map; the screen that picks the map;
/// and the buttons that start the match and go back to the main menu (02-engine-core.md, The shell
/// file binds the match setup).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct SetupMenu {
    fields: SetupMenuFields,
}

/// What a match setup is made of.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetupMenuFields {
    pub layout: DeclaredName,
    pub start: DeclaredName,
    pub back: DeclaredName,
    pub slots: Vec<SetupSlot>,
    pub players: Vec<SetupPlayer>,
    pub picks: Vec<SetupPick>,
    pub teams: SetupTeams,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<SetupOption>,
    pub map: SetupMap,
    pub map_list: SetupMapList,
}

/// The windows of a player slot: the combo box of its player, none for the player's own slot,
/// those of its pick of each of the setup's choices, in their order, and that of its team.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetupSlot {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<DeclaredName>,
    pub picks: Vec<DeclaredName>,
    pub team: DeclaredName,
}

/// What another player slot's player may be, a row of its combo box: its text, and who takes the
/// slot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetupPlayer {
    pub text: TextId,
    pub seat: SetupSeat,
}

/// Who takes a player slot of a row: a player who joins, whom a hosted session waits for; no one,
/// though a late join may take it as the mode admits; or the mode's bot of its name. A skirmish
/// leaves an open slot and a closed one alike empty (02-engine-core.md, A host's Open waits for a
/// player).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SetupSeat {
    Open,
    Closed,
    Bot(DeclaredName),
}

impl SetupSeat {
    /// The bot of a bot's row; none of an open or a closed one.
    pub const fn bot(&self) -> Option<&DeclaredName> {
        match self {
            Self::Bot(bot) => Some(bot),
            Self::Open | Self::Closed => None,
        }
    }
}

/// The rows of a player slot's pick of the mode's choice `choice`: the row of no pick, then one
/// of each value it offers here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetupPick {
    pub choice: DeclaredName,
    pub unpicked: TextId,
    pub values: Vec<NamedRow>,
}

/// The rows of a player slot's team: the row of a team of its own, then one of each team that
/// makes allies.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetupTeams {
    pub unpicked: TextId,
    pub teams: Vec<NamedRow>,
}

/// A row that picks what the mode names `name`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NamedRow {
    pub name: DeclaredName,
    pub text: TextId,
}

/// The window that picks a value of the mode's option `option`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetupOption {
    pub option: DeclaredName,
    pub window: DeclaredName,
    pub values: OptionValues,
}

/// The values an option's window picks: a combo box's, a row of each, or a check box's two.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum OptionValues {
    Rows(Vec<ValueRow>),
    Check { unchecked: Scalar, checked: Scalar },
}

/// A row that picks an option's value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ValueRow {
    pub value: Scalar,
    pub text: TextId,
}

/// The windows of the setup's map: its name's, the button that opens the map list, the preview's,
/// and a button for each start, the player slots' pick of the mode's choice `choice`, the n-th
/// button's the n-th of `values`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetupMap {
    pub name: DeclaredName,
    pub open: DeclaredName,
    pub preview: DeclaredName,
    pub choice: DeclaredName,
    pub values: Vec<DeclaredName>,
    pub starts: Vec<DeclaredName>,
}

/// The screen that picks the map, over the setup: its layout, its list of the mode's maps, the
/// radio button that names where they come from, always checked, if the layout has one, the
/// preview of the one selected and its starts', the buttons that take it and that keep the
/// setup's, and the setup's windows that hide while it shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetupMapList {
    pub layout: DeclaredName,
    pub list: DeclaredName,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<DeclaredName>,
    pub preview: DeclaredName,
    pub starts: Vec<DeclaredName>,
    pub accept: DeclaredName,
    pub back: DeclaredName,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub covers: Vec<DeclaredName>,
}

impl SetupMenu {
    /// The setup of `fields`; an error for one whose first player slot is not the player's alone,
    /// of a slot of another count of picks' windows than the setup's choices, whose players offer
    /// no bot and none, whose starts and their values differ in count, whose
    /// map list shows another count of starts, or that names a window of its layout twice.
    pub fn new(fields: SetupMenuFields) -> Result<Self, SetupMenuError> {
        let (own, others) = (fields.slots.split_first()).ok_or(SetupMenuError::NoSlot)?;
        if own.player.is_some() {
            return Err(SetupMenuError::OwnPlayer);
        }
        if others.iter().any(|slot| slot.player.is_none()) {
            return Err(SetupMenuError::NoPlayer);
        }
        let picks = fields.picks.len();
        if let Some(slot) = (fields.slots.iter()).position(|slot| slot.picks.len() != picks) {
            return Err(SetupMenuError::Picks {
                slot,
                windows: fields.slots[slot].picks.len(),
                picks,
            });
        }
        let first = fields.players.first();
        if first.is_none_or(|player| player.seat.bot().is_some()) {
            return Err(SetupMenuError::NoEmptyPlayer);
        }
        let [starts, values, listed] = [
            fields.map.starts.len(),
            fields.map.values.len(),
            fields.map_list.starts.len(),
        ];
        if starts != values || starts != listed {
            return Err(SetupMenuError::Starts {
                starts,
                values,
                listed,
            });
        }
        let mut named: Vec<&DeclaredName> = fields.windows().collect();
        named.sort_unstable();
        if let Some(twice) = named.windows(2).find(|pair| pair[0] == pair[1]) {
            return Err(SetupMenuError::WindowTwice(twice[0].clone()));
        }
        let list = &fields.map_list;
        let mut named: Vec<&DeclaredName> = ([&list.list, &list.preview, &list.accept, &list.back]
            .into_iter())
        .chain(&list.source)
        .chain(&list.starts)
        .collect();
        named.sort_unstable();
        if let Some(twice) = named.windows(2).find(|pair| pair[0] == pair[1]) {
            return Err(SetupMenuError::WindowTwice(twice[0].clone()));
        }
        Ok(Self { fields })
    }

    pub const fn fields(&self) -> &SetupMenuFields {
        &self.fields
    }
}

impl SetupMenuFields {
    /// Each window of the setup's layout it binds, those the map list covers aside.
    fn windows(&self) -> impl Iterator<Item = &DeclaredName> {
        let map = &self.map;
        let slots = (self.slots.iter())
            .flat_map(|slot| (slot.player.iter()).chain(&slot.picks).chain([&slot.team]));
        [&self.start, &self.back, &map.name, &map.open, &map.preview]
            .into_iter()
            .chain(slots)
            .chain(self.options.iter().map(|option| &option.window))
            .chain(&map.starts)
    }
}

/// A package's file is untrusted, so a setup `new` refuses fails to read.
impl<'de> Deserialize<'de> for SetupMenu {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let fields = SetupMenuFields::deserialize(deserializer)?;
        Self::new(fields).map_err(D::Error::custom)
    }
}

#[cfg(feature = "internals")]
pub(crate) mod samples {
    use campfire_common::DeclaredName;
    use campfire_values::{Scalar, TextId};

    use crate::setup_menu::{
        NamedRow, OptionValues, SetupMap, SetupMapList, SetupMenu, SetupMenuFields, SetupOption,
        SetupPick, SetupPlayer, SetupSeat, SetupSlot, SetupTeams, ValueRow,
    };

    impl SetupMenu {
        /// A setup of three player slots on a map of up to three starts, of what the test
        /// packages' skirmish offers: its bot `builder`; its choice `faction` of `base` and
        /// `outpost`, and `color` of `gold`, `red` and `blue`; its teams `player_1` and
        /// `player_2`; its option `start_money` in the combo box `money` and `limit` in a check
        /// box. The n-th slot's windows are `player_n`, `faction_n`, `color_n` and `team_n`, its
        /// start's `start_n`, from 0.
        pub fn sample_fields() -> SetupMenuFields {
            let name = |text: &str| DeclaredName::new(text).expect("a sample's name");
            let text = |text: &str| TextId::new(text).expect("a sample's text");
            let row = |own: &str| NamedRow {
                name: name(own),
                text: text(own),
            };
            let each = |of: &str| (0..3).map(|n| name(&format!("{of}_{n}"))).collect();
            SetupMenuFields {
                layout: name("setup"),
                start: name("start"),
                back: name("back"),
                slots: (0..3)
                    .map(|n| SetupSlot {
                        player: (n > 0).then(|| name(&format!("player_{n}"))),
                        picks: ["faction", "color"]
                            .map(|choice| name(&format!("{choice}_{n}")))
                            .into(),
                        team: name(&format!("team_{n}")),
                    })
                    .collect(),
                players: vec![
                    SetupPlayer {
                        text: text("open"),
                        seat: SetupSeat::Open,
                    },
                    SetupPlayer {
                        text: text("builder"),
                        seat: SetupSeat::Bot(name("builder")),
                    },
                    SetupPlayer {
                        text: text("closed"),
                        seat: SetupSeat::Closed,
                    },
                ],
                picks: vec![
                    SetupPick {
                        choice: name("faction"),
                        unpicked: text("random"),
                        values: vec![row("base"), row("outpost")],
                    },
                    SetupPick {
                        choice: name("color"),
                        unpicked: text("any"),
                        values: vec![row("gold"), row("red"), row("blue")],
                    },
                ],
                teams: SetupTeams {
                    unpicked: text("alone"),
                    teams: vec![row("player_1"), row("player_2")],
                },
                options: vec![
                    SetupOption {
                        option: name("start_money"),
                        window: name("money"),
                        values: OptionValues::Rows(
                            [100, 5000]
                                .map(|value| ValueRow {
                                    value: Scalar::Int(value),
                                    text: text(&format!("money-{value}")),
                                })
                                .into(),
                        ),
                    },
                    SetupOption {
                        option: name("limit"),
                        window: name("limit"),
                        values: OptionValues::Check {
                            unchecked: Scalar::Int(0),
                            checked: Scalar::Int(1),
                        },
                    },
                ],
                map: SetupMap {
                    name: name("map_name"),
                    open: name("map_open"),
                    preview: name("map_preview"),
                    choice: name("start_place"),
                    values: (1..=3).map(|n| name(&format!("place_{n}"))).collect(),
                    starts: each("start"),
                },
                map_list: SetupMapList {
                    layout: name("map_list"),
                    list: name("maps"),
                    source: Some(name("own_maps")),
                    preview: name("preview"),
                    starts: each("start"),
                    accept: name("accept"),
                    back: name("cancel"),
                    covers: vec![name("map_preview")],
                },
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use campfire_codec::Toml;

    use super::*;

    #[test]
    fn a_setup_binds_each_window_once_and_reads_as_it_writes() {
        let setup = SetupMenu::new(SetupMenu::sample_fields()).unwrap();
        let text = Toml::write(&setup);
        assert_eq!(Toml::parse::<SetupMenu>(&text).unwrap(), setup);
        let name = |text: &str| DeclaredName::new(text).unwrap();
        let refused = |change: fn(&mut SetupMenuFields)| {
            let mut fields = SetupMenu::sample_fields();
            change(&mut fields);
            SetupMenu::new(fields).unwrap_err()
        };
        assert_eq!(
            refused(|fields| fields.slots.clear()),
            SetupMenuError::NoSlot
        );
        assert_eq!(
            refused(|fields| fields.slots.swap(0, 1)),
            SetupMenuError::OwnPlayer
        );
        assert_eq!(
            refused(|fields| fields.slots[2].player = None),
            SetupMenuError::NoPlayer
        );
        assert_eq!(
            refused(|fields| drop(fields.slots[2].picks.pop())),
            SetupMenuError::Picks {
                slot: 2,
                windows: 1,
                picks: 2
            }
        );
        assert_eq!(
            refused(|fields| fields.players.swap(0, 1)),
            SetupMenuError::NoEmptyPlayer
        );
        // A closed row is as empty as an open one, so it may come first.
        let mut closed_first = SetupMenu::sample_fields();
        closed_first.players.swap(0, 2);
        assert!(SetupMenu::new(closed_first).is_ok());
        // Each row writes its seat by its name, a bot's by its bot's.
        let seats = "seat = \"open\"\n\n[[players]]\ntext = \"builder\"\n\n[players.seat]\n\
                     bot = \"builder\"\n\n[[players]]\ntext = \"closed\"\nseat = \"closed\"\n";
        assert!(text.contains(seats), "{text}");
        assert_eq!(
            refused(|fields| drop(fields.map.values.pop())),
            SetupMenuError::Starts {
                starts: 3,
                values: 2,
                listed: 3
            }
        );
        assert_eq!(
            refused(|fields| fields.options[1].window = fields.slots[1].team.clone()),
            SetupMenuError::WindowTwice(name("team_1"))
        );
        assert_eq!(
            refused(|fields| fields.slots[0].picks[1] = fields.slots[2].picks[0].clone()),
            SetupMenuError::WindowTwice(name("faction_2"))
        );
        assert_eq!(
            refused(|fields| fields.map_list.accept = fields.map_list.list.clone()),
            SetupMenuError::WindowTwice(name("maps"))
        );
        // A file of no player slot does not read.
        let mut fields = SetupMenu::sample_fields();
        fields.slots.clear();
        assert!(Toml::parse::<SetupMenu>(&Toml::write(&fields)).is_err());
    }
}
