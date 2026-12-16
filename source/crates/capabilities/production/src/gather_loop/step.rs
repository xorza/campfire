use bevy_ecs::entity::Entity;
use campfire_math::Vec3;
use campfire_sim::StableId;

use crate::gatherer::NodeAt;

/// What a worker does in its loop this tick.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Step {
    /// Nothing changes.
    Hold,
    /// It walks to the point.
    Walk(Vec3),
    /// It stands where it is, its step as it was.
    Stand,
    /// Its loop ends.
    Stop,
    /// Its windup ends with nothing taken, as a tag blocks its `use` group or it carries another
    /// resource than its gather's, and its node frees.
    Interrupt(Entity),
    /// It goes on to this node.
    Retarget(NodeAt),
    /// It waits at its node.
    Wait,
    /// It holds the node of this entity, and gathers.
    Take(Entity),
    /// Its windup at the node of this entity ends: it takes its gather's unit, up to what its
    /// trip carries.
    Collect(Entity),
    /// It takes its load to this drop-off.
    Choose(StableId),
    /// It stands at this drop-off, which it reached, until its load joins its player's.
    Unload(StableId),
    /// Its load joins its player's resources, and it goes on as given.
    Deliver(Onward),
    /// It regroups at the unit of this id, none until it chooses one.
    Regroup(Option<StableId>),
}

/// Where a worker goes once its load joins its player's: on to a node, to regroup, or nowhere, as
/// its loop ends.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Onward {
    To(NodeAt),
    Regroup,
    End,
}

impl Step {
    /// Whether the loop takes another step in the tick after this one.
    pub(super) const fn goes_on(self) -> bool {
        matches!(
            self,
            Self::Retarget(_)
                | Self::Collect(_)
                | Self::Choose(_)
                | Self::Deliver(_)
                | Self::Regroup(_)
        )
    }
}
