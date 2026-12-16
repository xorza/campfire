use std::num::NonZeroUsize;

use campfire_actions::{
    Amount, EffectData, EffectError, EffectResolveCx, EffectRuleCx, ListedAt, ListedEffect,
    ListedEffects, ListedSpec,
};
use campfire_common::{DeclaredName, PlayerSlot};
use campfire_declarations::{BookError, Listed};
use campfire_players::GainKind;
use campfire_script::{
    ApiBuilder, ApiVersion, CallError, CapabilityRefusal, Checked, Ctx, Frame, MemberDecl,
    ScriptCall, Status, View,
};
use campfire_sim::Capability;
use campfire_values::{Number, ResourceId};
use serde::Deserialize;

use crate::error::ModeRefusal;
use crate::mode_api::ModeApi;

/// `resource = { name, amount, amount_max }`: `amount` of the player resource `name` to the
/// player of the unit it applies to, or a draw from it to `amount_max`, both included, from the
/// acting unit's sequence; a unit of no player takes none (04-capabilities/actions.md, A resource
/// is an effect).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResourceEffectData {
    pub name: DeclaredName,
    pub amount: Number,
    pub amount_max: Option<Number>,
}

/// A listed resource, its name resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ResourceEffectSpec {
    resource: ResourceId,
    least: Amount,
    most: Option<Amount>,
}

impl ResourceEffectData {
    /// Adds `amount` of `resource`, a gain of `kind`, to player `player_slot`'s in the call
    /// `frame` holds; a negative amount, or a sum past an integer, is refused.
    pub(crate) fn add(
        frame: &mut Frame,
        player_slot: PlayerSlot,
        resource: ResourceId,
        amount: i64,
        kind: GainKind,
    ) -> Result<(), ModeRefusal> {
        if amount < 0 {
            return Err(ModeRefusal::NegativeAmount);
        }
        ModeApi::resources_mut(frame, player_slot)
            .try_gain(resource, amount, kind)
            .ok_or(ModeRefusal::ResourceOverflow)
    }
}

impl Listed for ResourceEffectData {
    type Set = ListedEffects;

    const KEY: &'static str = "resource";

    const STATUS: Status = Status::Runs(ApiVersion::FIRST);

    fn api(api: &mut ApiBuilder<'_>) {
        let add_resource = MemberDecl::call(
            "add_resource",
            &[&["player", "name", "amount"]],
            "adds `amount`, at least 0, of the player resource `name`, one the mode declares, to `player`",
        );
        api.call(
            add_resource,
            |ctx: &mut Ctx, player: PlayerSlot, resource: ResourceId, amount: i64| -> Checked<()> {
                let mut frame = ctx.write()?;
                Self::add(&mut frame, player, resource, amount, GainKind::Script)
                    .map_err(|refusal| refusal.fail().into())
            },
        );
    }
}

impl ListedEffect for ResourceEffectData {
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
        [&self.amount].into_iter().chain(&self.amount_max).collect()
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
        Ok(Box::new(ResourceEffectSpec {
            resource: cx.names().try_named::<ResourceId>(self.name.as_str())?,
            least: cx.amount(&self.amount)?,
            most: cx.amount_if(self.amount_max.as_ref())?,
        }))
    }
}

impl ResourceEffectSpec {
    /// The amount it pays in `frame`: its least, or a draw from it to its most, of the acting
    /// unit's sequence; a most below the least draws the least.
    fn amount(self, frame: &mut Frame) -> i64 {
        let whole = |amount: Amount, frame: &mut Frame| {
            let amount = amount.number(frame).to_int();
            amount.expect("the load holds a count whole")
        };
        let least = whole(self.least, frame);
        let Some(most) = self.most else {
            return least;
        };
        let most = whole(most, frame).max(least);
        let span = usize::try_from(most - least + 1)
            .ok()
            .and_then(NonZeroUsize::new)
            .expect("a span of two counts of a u32 fits a usize");
        let drawn = frame
            .extension_mut::<ScriptCall>()
            .expect("every match with lists draws")
            .pick(span);
        least + i64::try_from(drawn).expect("a span of a u32 fits an i64")
    }
}

impl ListedSpec for ResourceEffectSpec {
    /// A sum past an integer fails the call, as `ctx.add_resource`'s does.
    fn queue(&self, at: ListedAt, frame: &mut Frame, view: &View) -> Result<(), CallError> {
        let Some(owner) = view.row(at.unit()).and_then(|row| row.owner) else {
            return Ok(());
        };
        let amount = self.amount(frame);
        ResourceEffectData::add(frame, owner, self.resource, amount, GainKind::Effect)
            .map_err(|refusal| CallError::Api(refusal.refused()))
    }
}
