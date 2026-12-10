use bevy_ecs::resource::Resource;
use campfire_declarations::{Report, Role};

/// The reveals the scripts queued since the last Vision stage began that the match refused, as
/// it held its most under way (04-capabilities/vision.md, The reveals have a most): a script's
/// fault, which a test or a console reads.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RefusedReveals(usize);

impl RefusedReveals {
    pub const fn get(self) -> usize {
        self.0
    }

    pub(crate) const fn set(&mut self, count: usize) {
        self.0 = count;
    }
}

impl Report for RefusedReveals {
    fn installed(_: &Role) -> Option<Self> {
        Some(Self::default())
    }
}
