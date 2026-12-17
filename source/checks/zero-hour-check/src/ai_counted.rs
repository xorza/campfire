use std::collections::BTreeMap;

use serde::Deserialize;
use serde::de::IgnoredAny;

/// The skirmish AI's data as the check counts it: each faction's build list, scripts, groups and
/// teams, their items unread, as the bot reads the file the import writes.
#[derive(Debug, Deserialize)]
pub(crate) struct AiCounted {
    pub(crate) factions: BTreeMap<String, FactionCounted>,
}

/// A faction's lists.
#[derive(Debug, Deserialize)]
pub(crate) struct FactionCounted {
    pub(crate) build_list: Vec<IgnoredAny>,
    pub(crate) scripts: Vec<IgnoredAny>,
    pub(crate) groups: Vec<GroupCounted>,
    pub(crate) teams: Vec<IgnoredAny>,
}

/// A group's scripts.
#[derive(Debug, Deserialize)]
pub(crate) struct GroupCounted {
    pub(crate) scripts: Vec<IgnoredAny>,
}
