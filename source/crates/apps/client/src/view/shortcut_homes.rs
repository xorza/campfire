use bevy::ecs::entity::Entity;
use bevy::ecs::resource::Resource;
use campfire_common::DeclaredName;

/// The windows of the laid powers' shortcut bar: its root, which shows while it shows a button,
/// and each button's and its frame's, from the first it fills; and the actions it fills them with,
/// by their names in the mode's package. Inserted once, in `BarSystems`, beside the bar's homes,
/// for a player whose pick has one (02-engine-core.md, The powers' shortcut bar).
#[derive(Resource, Debug)]
pub(crate) struct ShortcutHomes {
    pub(crate) root: Entity,
    pub(crate) buttons: Vec<ShortcutHome>,
    pub(crate) actions: Vec<DeclaredName>,
}

/// A button's window of the shortcut bar, and its frame's, which shows and hides with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ShortcutHome {
    pub(crate) button: Entity,
    pub(crate) frame: Entity,
}
