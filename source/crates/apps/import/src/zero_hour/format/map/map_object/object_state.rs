use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{self, Display, Formatter};

use serde::{Deserialize, Serialize};

use crate::zero_hour::format::map::map_dict::DictValue;

/// What a placed object's properties give it besides its place, as
/// `Object::updateObjValuesFromMapProperties` reads them: each panel flag it names, its health as
/// a percent of its most, its veterancy from 0, and the other properties that change what it is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ObjectState {
    pub(crate) flags: BTreeMap<PanelFlag, bool>,
    pub(crate) health_percent: Option<i32>,
    pub(crate) veterancy: i32,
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
            Self::MostHealth => "their most health",
            Self::Mood => "their mood",
            Self::Sight => "their sight",
            Self::Upgrade => "their upgrades",
            Self::Weather => "their look in snow",
            Self::Time => "their look at night",
            Self::Script => "their script",
        })
    }
}

impl ObjectState {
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
        // A property at the value the editor gives every object changes nothing
        // (`objectMaxHPs` of −1, an `objectTime` or an `objectWeather` of the map's).
        let (property, changes) = match (key, value) {
            (b"objectInitialHealth", DictValue::Int(percent)) => {
                self.health_percent = Some(percent);
                return;
            }
            (b"objectVeterancy", DictValue::Int(level)) => {
                self.veterancy = level;
                return;
            }
            (b"objectMaxHPs", DictValue::Int(most)) => (ObjectProperty::MostHealth, most >= 0),
            (b"objectAggressiveness", DictValue::Int(mood)) => (ObjectProperty::Mood, mood != 0),
            (b"objectVisualRange" | b"objectShroudClearingDistance", DictValue::Int(_)) => {
                (ObjectProperty::Sight, true)
            }
            (b"objectTime", DictValue::Int(time)) => (ObjectProperty::Time, time != 0),
            (b"objectWeather", DictValue::Int(weather)) => (ObjectProperty::Weather, weather != 0),
            (_, DictValue::Text(upgrade)) if key.starts_with(b"objectGrantUpgrade") => {
                (ObjectProperty::Upgrade, !upgrade.is_empty())
            }
            _ => return,
        };
        if changes {
            self.others.insert(property);
        } else {
            self.others.remove(&property);
        }
    }
}
