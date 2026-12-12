use std::sync::Arc;

use campfire_script::{CallError, Frame, View};

use crate::action_target::ActionTarget;
use crate::listed_effect::listed_spec::{EffectTo, ListedAt, ListedSpec};

/// An effect of a list: what it does, its module's own, and to whom.
#[derive(Debug, Clone)]
pub struct EffectSpec {
    pub(crate) does: Arc<dyn ListedSpec>,
    pub(crate) to: EffectTo,
}

impl EffectSpec {
    /// Queues `list` in the call `frame` holds, which `view` sees, in a list that reached
    /// `reached`: each effect to the unit reached, or to the acting unit, as its module queues it,
    /// to the first that fails the call.
    pub(crate) fn queue_all(
        list: &[Self],
        reached: ActionTarget,
        frame: &mut Frame,
        view: &View,
    ) -> Result<(), CallError> {
        for listed in list {
            let at = ListedAt {
                to: listed.to,
                reached,
            };
            listed.does.queue(at, frame, view)?;
        }
        Ok(())
    }
}
