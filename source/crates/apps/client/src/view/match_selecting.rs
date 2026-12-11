use bevy::ecs::resource::Resource;
use campfire_client_files::SelectingFile;

/// The mode's own package's selecting file, its default for a package of none, which the
/// selection's keys resolve against each match's tags as they come.
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub(crate) struct MatchSelecting(pub(crate) SelectingFile);
