use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{self, Display, Formatter};

use serde::{Deserialize, Serialize};

use crate::zero_hour::format::latin_1;
use crate::zero_hour::format::map::map_dict::DictValue;

/// What a placed object's properties give it besides its place, as
/// `Object::updateObjValuesFromMapProperties` reads them: each panel flag it names, its health as
/// a percent of its most, its veterancy from 0, the upgrade each `objectGrantUpgrade<n>` names by
/// its `n`, and the other properties that change what it is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ObjectState {
    pub(crate) flags: BTreeMap<PanelFlag, bool>,
    pub(crate) health_percent: Option<i32>,
    /// Its own most health, `objectMaxHPs`, which the editor's −1 and another type of value
    /// leave none, as `updateObjValuesFromMapProperties` reads it.
    pub(crate) most_health: Option<i32>,
    pub(crate) veterancy: i32,
    pub(crate) grants: BTreeMap<u32, String>,
    pub(crate) others: BTreeSet<ObjectProperty>,
}

/// A flag of an object a script or the map's editor sets (`TheObjectFlagsNames`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum PanelFlag {
    Enabled,
    Powered,
    Indestructible,
    Unsellable,
    Selectable,
    Recruitable,
    Targetable,
}

/// A property of a placed object the import makes nothing of, where its value is none the
/// object would have without it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ObjectProperty {
    MostHealth,
    Mood,
    Sight,
    Upgrade,
    Weather,
    Time,
    Script,
}

impl PanelFlag {
    const ALL: [Self; 7] = [
        Self::Enabled,
        Self::Powered,
        Self::Indestructible,
        Self::Unsellable,
        Self::Selectable,
        Self::Recruitable,
        Self::Targetable,
    ];

    /// The flag a script names `name`, compared as `changeObjectPanelFlagForSingleObject` does.
    pub(crate) fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|flag| flag.name() == name)
    }

    const fn name(self) -> &'static str {
        match self {
            Self::Enabled => "Enabled",
            Self::Powered => "Powered",
            Self::Indestructible => "Indestructible",
            Self::Unsellable => "Unsellable",
            Self::Selectable => "Selectable",
            Self::Recruitable => "AI Recruitable",
            Self::Targetable => "Player Targetable",
        }
    }

    /// The flag the property `key` of a placed object sets.
    const fn keyed(key: &[u8]) -> Option<Self> {
        Some(match key {
            b"objectEnabled" => Self::Enabled,
            b"objectPowered" => Self::Powered,
            b"objectIndestructible" => Self::Indestructible,
            b"objectUnsellable" => Self::Unsellable,
            b"objectSelectable" => Self::Selectable,
            b"objectRecruitableAI" => Self::Recruitable,
            b"objectTargetable" => Self::Targetable,
            _ => return None,
        })
    }
}

/// What a loss calls it.
impl Display for ObjectProperty {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::MostHealth => "their most health beside a wound, or of none",
            Self::Mood => "their mood",
            Self::Sight => "their sight",
            Self::Upgrade => "their upgrades of a name past what a name holds",
            Self::Weather => "their look in snow",
            Self::Time => "their look at night",
            Self::Script => "their script",
        })
    }
}

impl ObjectState {
    /// The `n` of a key `objectGrantUpgrade<n>`, as `updateObjValuesFromMapProperties` writes the
    /// keys it reads, of `n` in digits with no leading 0.
    fn grant_place(key: &[u8]) -> Option<u32> {
        let digits = key.strip_prefix(b"objectGrantUpgrade")?;
        let place: u32 = std::str::from_utf8(digits).ok()?.parse().ok()?;
        (place.to_string().as_bytes() == digits).then_some(place)
    }

    /// The upgrades it is given, in order: the names of its `objectGrantUpgrade<n>` from `n` 0 on,
    /// up to the first it lacks or holds empty, as `updateObjValuesFromMapProperties` counts them.
    pub(crate) fn upgrades(&self) -> impl Iterator<Item = &str> {
        (0..)
            .map_while(|place| self.grants.get(&place))
            .take_while(|upgrade| !upgrade.is_empty())
            .map(String::as_str)
    }

    /// Takes the property `key` of `value`, if it is one of its own; one set twice keeps its last
    /// value, and a flag's of another type is none, as the game's `Dict` reads it.
    pub(crate) fn take(&mut self, key: &[u8], value: DictValue<'_>) {
        if let Some(flag) = PanelFlag::keyed(key) {
            match value {
                DictValue::Bool(value) => self.flags.insert(flag, value),
                _ => self.flags.remove(&flag),
            };
            return;
        }
        if let Some(place) = Self::grant_place(key) {
            match value.text() {
                Some(upgrade) => self.grants.insert(place, latin_1::text(upgrade)),
                None => self.grants.remove(&place),
            };
            return;
        }
        if key == b"objectMaxHPs" {
            self.most_health = match value {
                DictValue::Int(most) if most >= 0 => Some(most),
                _ => None,
            };
            return;
        }
        // A property at the value the editor gives every object changes nothing (an
        // `objectTime` or an `objectWeather` of the map's).
        let (property, changes) = match (key, value) {
            (b"objectInitialHealth", DictValue::Int(percent)) => {
                self.health_percent = Some(percent);
                return;
            }
            (b"objectVeterancy", DictValue::Int(level)) => {
                self.veterancy = level;
                return;
            }
            (b"objectAggressiveness", DictValue::Int(mood)) => (ObjectProperty::Mood, mood != 0),
            (b"objectVisualRange" | b"objectShroudClearingDistance", DictValue::Int(_)) => {
                (ObjectProperty::Sight, true)
            }
            (b"objectTime", DictValue::Int(time)) => (ObjectProperty::Time, time != 0),
            (b"objectWeather", DictValue::Int(weather)) => (ObjectProperty::Weather, weather != 0),
            _ => return,
        };
        if changes {
            self.others.insert(property);
        } else {
            self.others.remove(&property);
        }
    }
}
