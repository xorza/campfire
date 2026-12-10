use bevy_ecs::world::World;
use campfire_common::Ticks;
use campfire_math::{Num, Vec3};
use campfire_script::{Effect, EffectKind, Frame};
use campfire_values::Team;

use crate::error::TooManyReveals;
use crate::refused_reveals::RefusedReveals;
use crate::reveals::{Reveal, Reveals};
use crate::vision_book::VisionBook;

/// A reveal a call queued: to `team`'s vision group, of the cells within `radius` of `position`, in
/// `ticks` Vision stages from the tick it applies in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct VisionEffect {
    pub team: Team,
    pub position: Vec3,
    pub(crate) radius: Num,
    pub(crate) ticks: Ticks,
}

impl Effect for VisionEffect {
    const KIND: EffectKind = EffectKind::Change;

    // A match with no grid sees nothing, so it keeps no reveal; one that holds its most under
    // way takes no more, and counts the reveal it refused.
    fn apply(self, world: &mut World, frame: &mut Frame) {
        let now = frame.now();
        if world.resource::<VisionBook>().grid().is_none() {
            return;
        }
        let last = now.after(Ticks::new(self.ticks.get() - 1));
        let pushed = world.resource_mut::<Reveals>().push(Reveal {
            team: self.team,
            position: self.position,
            radius: self.radius,
            last,
        });
        if pushed == Err(TooManyReveals) {
            let mut refused = world.resource_mut::<RefusedReveals>();
            let count = refused.get().saturating_add(1);
            refused.set(count);
        }
    }
}
