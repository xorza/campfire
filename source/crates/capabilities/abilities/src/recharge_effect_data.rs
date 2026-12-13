use std::sync::Arc;

use campfire_actions::{
    EffectData, EffectError, EffectResolveCx, EffectRuleCx, ListedAt, ListedEffect, ListedEffects,
    ListedSpec, SlotSelect,
};
use campfire_common::DeclaredName;
use campfire_declarations::{BookError, Listed};
use campfire_script::{ApiBuilder, ApiVersion, CallError, Frame, Status, View};
use campfire_sim::Capability;
use campfire_values::{ActionId, Number};
use serde::Deserialize;

use crate::abilities_effect::AbilitiesEffect;

/// `recharge = {}`: the cooldown of each cast the unit it applies to holds starts again, on its
/// player's too for one its player keeps, as a sabotage restarts a building's powers; a charge is
/// kept, and a unit of no slots takes nothing (04-capabilities/actions.md, A recharge starts each
/// cooldown again). `actions = [...]` starts those of the actions of its package of those names
/// alone, as an unpause starts one power's (04-capabilities/actions.md, A recharge may name its
/// actions). It gives scripts no call, as `ctx.cut_cooldown` changes a cooldown.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RechargeEffectData {
    pub actions: Option<Vec<DeclaredName>>,
}

/// A listed recharge: of each cast, or of the actions named.
#[derive(Debug, Clone, PartialEq, Eq)]
struct RechargeEffectSpec {
    actions: Option<Vec<ActionId>>,
}

impl Listed for RechargeEffectData {
    type Set = ListedEffects;

    const KEY: &'static str = "recharge";

    const STATUS: Status = Status::Runs(ApiVersion::FIRST);

    fn into_listed(self) -> Arc<dyn ListedEffect> {
        Arc::new(self)
    }

    fn api(_: &mut ApiBuilder<'_>) {}
}

impl ListedEffect for RechargeEffectData {
    fn needs(&self) -> Option<Capability> {
        Some(Capability::Abilities)
    }

    fn numbers(&self) -> Vec<&Number> {
        Vec::new()
    }

    fn durations(&self) -> Vec<&Number> {
        Vec::new()
    }

    fn counts(&self) -> Vec<&Number> {
        Vec::new()
    }

    fn modifier(&self) -> Option<&DeclaredName> {
        None
    }

    fn held(&self) -> Vec<&EffectData> {
        Vec::new()
    }

    fn takes_point(&self) -> bool {
        false
    }

    fn rule(&self, _: &dyn EffectRuleCx) -> Result<(), BookError> {
        Ok(())
    }

    fn resolve(&self, cx: &mut dyn EffectResolveCx) -> Result<Box<dyn ListedSpec>, EffectError> {
        let names = cx.names();
        let actions = self.actions.as_ref().map(|actions| {
            let named =
                |name: &DeclaredName| names.named::<ActionId>((names.package(), name.as_str()));
            actions.iter().map(named).collect::<Result<Vec<_>, _>>()
        });
        Ok(Box::new(RechargeEffectSpec {
            actions: actions.transpose()?,
        }))
    }
}

impl ListedSpec for RechargeEffectSpec {
    fn queue(&self, at: ListedAt, frame: &mut Frame, _: &View) -> Result<(), CallError> {
        let unit = at.unit();
        match &self.actions {
            None => frame.queue(AbilitiesEffect::Recharge {
                unit,
                slots: SlotSelect::All,
            }),
            Some(actions) => {
                for &action in actions {
                    frame.queue(AbilitiesEffect::Recharge {
                        unit,
                        slots: SlotSelect::Action(action),
                    });
                }
            }
        }
        Ok(())
    }
}
