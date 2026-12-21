use std::fmt::Debug;

use campfire_script::{CallError, Frame, View};
use campfire_sim::StableId;

use crate::action_target::ActionTarget;

/// What a listed effect does, its names resolved as its action loaded: the module's own type,
/// which queues its effect in a call of the action.
pub trait ListedSpec: Debug + Send + Sync {
    /// Queues its effect in the call `frame` holds, which `view` sees, where `at` places it; an
    /// error fails the call, as the same `ctx` call fails.
    fn queue(&self, at: ListedAt, frame: &mut Frame, view: &View) -> Result<(), CallError>;
}

/// Where a listed effect applies: to `to`, in a list that reached `reached`, at the unit `to`
/// names, none where it names a place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListedAt {
    pub to: EffectTo,
    pub reached: ActionTarget,
    unit: Option<StableId>,
}

impl ListedAt {
    /// Where the effect to `to` of a list that reached `reached` applies, in the call `frame`
    /// holds, which `view` sees; none for an effect to a maker the acting unit is tied to none
    /// of, or whose maker is gone, which applies to none
    /// (04-capabilities/actions.md, An effect may reach the acting unit's maker).
    pub(crate) fn of(
        to: EffectTo,
        reached: ActionTarget,
        frame: &Frame,
        view: &View,
    ) -> Option<Self> {
        let unit = match to {
            EffectTo::Reached => reached.unit(),
            EffectTo::Source => frame.running().acting(),
            EffectTo::Maker => {
                let maker = view
                    .row(frame.running().acting()?)
                    .and_then(|row| row.maker)?;
                view.row(maker)?;
                Some(maker)
            }
        };
        Some(Self { to, reached, unit })
    }

    /// The unit the effect applies to: the unit the list reached, the acting unit, or its maker.
    pub const fn unit(self) -> StableId {
        self.unit
            .expect("an effect that takes no place applies to a unit")
    }
}

/// Whom an effect applies to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EffectTo {
    /// The unit the list reached: a cast's target, or the unit a delivery hit.
    #[default]
    Reached,
    /// The acting unit.
    Source,
    /// The unit the acting unit is tethered to.
    Maker,
}
