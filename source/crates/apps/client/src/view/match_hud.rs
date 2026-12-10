use bevy::ecs::resource::Resource;
use campfire_client_files::HudFile;

/// The mode's own package's HUD file, its default for a package of none, as the match's frames
/// read it.
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub(crate) struct MatchHud(pub(crate) HudFile);

impl MatchHud {
    /// Whether a tag's mark shows an icon, so a living unit's stand holds a quad for it.
    pub(crate) fn shows_tag_icons(&self) -> bool {
        self.0.tag_marks.iter().any(|mark| mark.icon.is_some())
    }
}
