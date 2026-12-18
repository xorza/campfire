use bevy::ecs::resource::Resource;

/// What the shell shows: its main menu; its setup of a match, with the map selected in the map
/// list, by its place, while the list shows over it; or its options menu.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum ShellScreen {
    #[default]
    MainMenu,
    Setup {
        listed: Option<usize>,
    },
    Options,
    Lobby,
}
