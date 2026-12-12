use std::sync::Arc;

use campfire_actions::{
    Amount, EffectData, EffectError, EffectResolveCx, EffectRuleCx, ListedAt, ListedEffect,
    ListedEffects, ListedSpec,
};
use campfire_common::DeclaredName;
use campfire_declarations::{BookError, Listed};
use campfire_script::{ApiBuilder, ApiVersion, CallError, CapabilityRefusal, Frame, Status, View};
use campfire_sim::Capability;
use campfire_values::{Number, ResourceId};
use serde::Deserialize;

use crate::mode_api::ModeApi;
use crate::resource_effect_data::ResourceEffectData;

/// `steal = { name, amount }`: takes `amount` of the player resource `name`, or all its player
/// holds when it holds less, from the player of the unit it applies to, and gives it to the player
/// its list acts for; nothing from a player in debt, from a unit of no player, or for a list of
/// none
/// (capture-hack-and-sabotage.md, A steal moves money between players). It gives scripts no call,
/// as `ctx.take_resource` and `ctx.add_resource` move a resource.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StealEffectData {
    pub name: DeclaredName,
    pub amount: Number,
}

/// A listed steal, its name resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct StealEffectSpec {
    resource: ResourceId,
    amount: Amount,
}

impl Listed for StealEffectData {
    type Set = ListedEffects;

    const KEY: &'static str = "steal";

    const STATUS: Status = Status::Runs(ApiVersion::FIRST);

    fn into_listed(self) -> Arc<dyn ListedEffect> {
        Arc::new(self)
    }

    fn api(_: &mut ApiBuilder<'_>) {}
}

impl ListedEffect for StealEffectData {
    fn needs(&self) -> Option<Capability> {
        None
    }

    fn numbers(&self) -> Vec<&Number> {
        self.counts()
    }

    fn durations(&self) -> Vec<&Number> {
        Vec::new()
    }

    fn counts(&self) -> Vec<&Number> {
        vec![&self.amount]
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

    fn resolve(&self, cx: &mut dyn EffectResolveCx) -> Result<Arc<dyn ListedSpec>, EffectError> {
        Ok(Arc::new(StealEffectSpec {
            resource: cx.names().named::<ResourceId>(self.name.as_str())?,
            amount: cx.amount(&self.amount)?,
        }))
    }
}

impl ListedSpec for StealEffectSpec {
    /// A sum past an integer for the thief fails the call, as `ctx.add_resource`'s does.
    fn queue(&self, at: ListedAt, frame: &mut Frame, view: &View) -> Result<(), CallError> {
        let victim = view.row(at.unit(frame)).and_then(|row| row.owner);
        let allegiance = frame.allegiance();
        let thief = allegiance.expect("an action's list runs for its caster's allegiance");
        let (Some(victim), Some(thief)) = (victim, thief.owner) else {
            return Ok(());
        };
        let amount = self.amount.number(frame).to_int();
        let amount = amount.expect("the load holds a count whole");
        let held = ModeApi::resources_mut(frame, victim);
        let taken = amount.min(held.amount(self.resource).max(0));
        held.add(self.resource, -taken)
            .expect("a take of what the player holds");
        ResourceEffectData::add(frame, thief, self.resource, taken)
            .map_err(|refusal| CallError::Api(refusal.refused()))
    }
}
