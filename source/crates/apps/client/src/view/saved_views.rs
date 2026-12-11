use bevy::ecs::resource::Resource;
use campfire_console::CameraPose;

/// The camera's saved views, one for each slot of the keys file's rows of views, each the rig's
/// pose as its save left it (selection-and-camera.md, A view is the camera's pose).
#[derive(Resource, Debug, Default)]
pub(crate) struct SavedViews(Vec<Option<CameraPose>>);

impl SavedViews {
    /// Saves `pose` as the view of `slot`.
    pub(crate) fn save(&mut self, slot: usize, pose: CameraPose) {
        if self.0.len() <= slot {
            self.0.resize(slot + 1, None);
        }
        self.0[slot] = Some(pose);
    }

    /// The view `slot` saved; none for one never saved.
    pub(crate) fn recall(&self, slot: usize) -> Option<CameraPose> {
        self.0.get(slot).copied().flatten()
    }
}
