use bevy::ecs::resource::Resource;

/// What the shell shows: its main menu, or its setup of a match, with the map selected in the map
/// list, by its place, while the list shows over it.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum ShellScreen {
    #[default]
    MainMenu,
    Setup {
        listed: Option<usize>,
    },
}
