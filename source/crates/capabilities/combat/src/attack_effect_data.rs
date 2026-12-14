use std::any::Any;
use std::num::NonZeroU8;

use campfire_actions::{
    ActionData, ActionTarget, ActionsData, AttackAim, EffectData, EffectError, EffectResolveCx,
    EffectRuleCx, EffectTo, ListedAt, ListedEffect, ListedEffects, ListedSpec,
};
use campfire_common::DeclaredName;
use campfire_declarations::{BookCx, BookError, Listed};
use campfire_script::{ApiBuilder, ApiVersion, CallError, Frame, Status, View};
use campfire_sim::Capability;
use campfire_stats::{ModifierAppliers, Way};
use campfire_values::{ModifierId, Number, PackageIndex};
use serde::Deserialize;

use crate::combat_effect::CombatEffect;

/// `attack = { modifier, shots }`: gives its acting unit the unit it applies to, or the point
/// its list reached, as its attack target, which it chases as an order's until the target dies,
/// it fired its `shots` at it, when given, or another order comes, while it holds the modifier
/// `modifier` of the action's package, as Zero Hour's Missile Defender locks its weapon at its
/// laser's target and the Scud Storm fires its nine missiles at its power's point
/// (04-capabilities/combat.md, An ability may give its unit a target; superweapons.md, The Scud
/// Storm is an attack its power orders).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AttackEffectData {
    pub modifier: DeclaredName,
    pub shots: Option<NonZeroU8>,
}

/// A listed attack, its modifier resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct AttackEffectSpec {
    modifier: ModifierId,
    shots: Option<NonZeroU8>,
}

impl Listed for AttackEffectData {
    type Set = ListedEffects;

    const KEY: &'static str = "attack";

    const STATUS: Status = Status::Runs(ApiVersion::FIRST);

    fn api(_: &mut ApiBuilder<'_>) {}
}

impl AttackEffectData {
    /// The attacks of every package's actions, each with its package.
    pub(crate) fn listed<'a>(
        cx: &'a BookCx<'_>,
    ) -> impl Iterator<Item = (PackageIndex, &'a Self)> + 'a {
        cx.packages().flat_map(|(package, source)| {
            let actions = source.content.get::<ActionsData>();
            let actions = actions.into_iter().flat_map(|actions| actions.0.values());
            actions
                .flat_map(ActionData::effects)
                .filter_map(move |effect| {
                    let listed: &dyn Any = effect.does.as_ref();
                    Some((package, listed.downcast_ref::<Self>()?))
                })
        })
    }

    /// Adds that each attack of every package's actions applies its modifier with no action, as
    /// its unit's attack target holds it.
    #[expect(
        clippy::unnecessary_wraps,
        reason = "a book's builder and an extension take the build's signature"
    )]
    pub(crate) fn applied_ways(
        cx: &BookCx<'_>,
        appliers: &mut ModifierAppliers,
    ) -> Result<(), BookError> {
        for (package, attack) in Self::listed(cx) {
            appliers.apply(package, attack.modifier.as_str(), Way::NoAction);
        }
        Ok(())
    }
}

impl ListedEffect for AttackEffectData {
    fn needs(&self) -> Option<Capability> {
        Some(Capability::Combat)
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

    /// None: its unit's attack target holds its modifier, with no action, not its action.
    fn modifier(&self) -> Option<&DeclaredName> {
        None
    }

    fn held(&self) -> Vec<&EffectData> {
        Vec::new()
    }

    fn takes_point(&self) -> bool {
        true
    }

    fn rule(&self, _: &dyn EffectRuleCx) -> Result<(), BookError> {
        Ok(())
    }

    fn resolve(&self, cx: &mut dyn EffectResolveCx) -> Result<Box<dyn ListedSpec>, EffectError> {
        let names = cx.names();
        let modifier = names.try_named::<ModifierId>((names.package(), self.modifier.as_str()))?;
        Ok(Box::new(AttackEffectSpec {
            modifier,
            shots: self.shots,
        }))
    }
}

impl ListedSpec for AttackEffectSpec {
    fn queue(&self, at: ListedAt, frame: &mut Frame, _: &View) -> Result<(), CallError> {
        let aim = match (at.to, at.reached) {
            (EffectTo::Reached, ActionTarget::Point(point)) => AttackAim::Ground(point),
            _ => AttackAim::Enemy(at.unit()),
        };
        frame.queue(CombatEffect::Attack {
            aim,
            modifier: self.modifier,
            shots: self.shots,
        });
        Ok(())
    }
}
