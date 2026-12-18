use std::collections::{BTreeMap, btree_map};
use std::num::NonZeroU32;

use campfire_common::DeclaredName;
use campfire_mode::ModeParam;
use serde::{Deserialize, Serialize};

use campfire_values::{PackagePath, ScriptSource};

/// The bots a mode names, by name, as its `data/mode.toml` gives them under `bots`, which a host
/// gives a player slot by its name (08-sessions.md, A mode names its bots).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct BotList(BTreeMap<DeclaredName, BotData>);

/// A bot: its script, the period of its think, its params, which lie over the mode's, and the
/// path of its data file in the mode's package, which `ctx.data` reads, none for a bot of none
/// (03-game-scripting.md, A bot reads a data file of its package).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BotData {
    pub script: ScriptSource,
    pub think_ms: NonZeroU32,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub params: BTreeMap<DeclaredName, ModeParam>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<PackagePath>,
}

impl BotList {
    /// The key the mode's file names its bots under.
    pub const KEY: &'static str = "bots";

    /// The bots of `bots`, each by its name.
    pub const fn new(bots: BTreeMap<DeclaredName, BotData>) -> Self {
        Self(bots)
    }

    /// Each bot, by its name, in the order of their names.
    pub(crate) fn iter(&self) -> impl ExactSizeIterator<Item = (&DeclaredName, &BotData)> {
        self.0.iter()
    }

    /// The bot `name`; none for a name the mode does not give.
    pub(crate) fn get(&self, name: &DeclaredName) -> Option<&BotData> {
        self.0.get(name)
    }
}

impl<'a> IntoIterator for &'a BotList {
    type Item = (&'a DeclaredName, &'a BotData);
    type IntoIter = btree_map::Iter<'a, DeclaredName, BotData>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}
