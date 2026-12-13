use campfire_script::{CallError, Frame, View};

use crate::action_target::ActionTarget;
use crate::listed_effect::effect_spec::EffectSpec;

/// A list an effect holds and queues as it applies, its names resolved as its action loaded, as
/// a case of `first` holds its `then`.
#[derive(Debug, Clone)]
pub struct AppliedList(pub(crate) Box<[EffectSpec]>);

impl AppliedList {
    /// Queues the list in the call `frame` holds, which `view` sees, as the effect that holds it
    /// applies in a list that reached `reached`.
    pub fn queue(
        &self,
        reached: ActionTarget,
        frame: &mut Frame,
        view: &View,
    ) -> Result<(), CallError> {
        EffectSpec::queue_all(&self.0, reached, frame, view)
    }
}
