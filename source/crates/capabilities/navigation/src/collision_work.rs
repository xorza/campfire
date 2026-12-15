use bevy_ecs::resource::Resource;
use campfire_declarations::{Report, Role};
use campfire_vitals::{Counter, SampleWindow};

/// The pairs of bodies near each other that collision's broadphase found, every tick's: what
/// its checks of each pair cost, deterministic, so a play counts the same on every machine
/// (02-engine-core.md, Work is counted where it is done).
#[derive(Resource, Debug, Default)]
pub struct CollisionWork {
    pairs: Counter,
}

impl CollisionWork {
    pub(crate) fn found(&mut self, pairs: usize) {
        self.pairs
            .add(u64::try_from(pairs).expect("a tick's pairs fit 64 bits"));
    }

    /// The pairs since the last take of `window`.
    pub const fn take(&mut self, window: SampleWindow) -> u64 {
        self.pairs.take(window)
    }

    /// The pairs since the match began.
    pub const fn total(&self) -> u64 {
        self.pairs.total()
    }
}

impl Report for CollisionWork {
    fn installed(_: &Role) -> Option<Self> {
        Some(Self::default())
    }
}
