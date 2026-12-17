use bevy_ecs::entity::Entity;
use campfire_sim::StableId;
use campfire_units::WalkGoal;

use crate::gatherer::NodeAt;

/// What a worker does in its loop this tick.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Step {
    /// Nothing changes.
    Hold,
    /// It walks to the goal.
    Walk(WalkGoal),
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
    /// It reached the start of the drive of `dock`, which it enters, holding the node of this
    /// entity for a node (04-capabilities/production.md, A dock may drive its gatherer through).
    Enter {
        dock: StableId,
        node: Option<Entity>,
    },
    /// It reached the end of the drive of the dock it leaves, and goes on.
    Exited,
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
    Deliver(LoadJoin),
    /// It regroups at the unit of this id, none until it chooses one.
    Regroup(Option<StableId>),
}

/// A worker's delivery: where it goes once its load joins its player's, and the drop-off it delivers
/// at, none for no load, which it leaves by its drive for one of a drive
/// (04-capabilities/production.md, A dock may drive its gatherer through).
#[derive(Debug, Clone, Copy)]
pub(crate) struct LoadJoin {
    pub(super) onward: Onward,
    pub(super) at: Option<StableId>,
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
                | Self::Enter { .. }
                | Self::Exited
                | Self::Collect(_)
                | Self::Choose(_)
                | Self::Deliver(_)
                | Self::Regroup(_)
        )
    }
}
