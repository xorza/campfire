use campfire_actions::{ActionTarget, Aim};
use campfire_math::Vec3 as SimVec3;
use campfire_sim::StableId;

/// What an action takes as its target: a unit, a point, a direction's among them, or nothing, as
/// no action does. One rule for a cast's key and its button of the panel (02-engine-core.md, The
/// command panel shows casts).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CastTakes {
    Unit,
    Point,
    Nothing,
}

impl CastTakes {
    /// What an action that aims as `aim` says takes; nothing for no action.
    pub(crate) const fn of(aim: Option<&Aim>) -> Self {
        match aim {
            Some(Aim::Unit { .. }) => Self::Unit,
            Some(Aim::Point { .. } | Aim::Direction) => Self::Point,
            Some(Aim::None) | None => Self::Nothing,
        }
    }

    /// The target it takes, `under` the unit under the cursor and `point` the ground point under
    /// it: none when the cursor shows none, which the sim refuses of an action that needs one.
    pub(crate) fn target(self, under: Option<StableId>, point: Option<SimVec3>) -> ActionTarget {
        let target = match self {
            Self::Unit => under.map(ActionTarget::Unit),
            Self::Point => point.map(ActionTarget::Point),
            Self::Nothing => None,
        };
        target.unwrap_or(ActionTarget::None)
    }
}
