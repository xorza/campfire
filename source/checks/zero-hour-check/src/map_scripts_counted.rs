use serde::Deserialize;
use serde::de::IgnoredAny;

/// A map's scripts as the check counts them: its scripts, those of a group and its calls, and its
/// groups, as the mode reads the file the import writes.
#[derive(Debug, Deserialize)]
pub(crate) struct MapScriptsCounted {
    pub(crate) scripts: Vec<ScriptCounted>,
    pub(crate) groups: Vec<IgnoredAny>,
}

/// A script's group and its calls.
#[derive(Debug, Deserialize)]
pub(crate) struct ScriptCounted {
    #[serde(default)]
    pub(crate) group: Option<usize>,
    pub(crate) conditions: Vec<Vec<IgnoredAny>>,
    pub(crate) actions: Vec<IgnoredAny>,
    pub(crate) actions_false: Vec<IgnoredAny>,
}
