use std::any::Any;
use std::sync::Arc;

use campfire_actions::{
    ActionData, ActionsData, EffectData, EffectError, EffectResolveCx, EffectRuleCx, ListedAt,
    ListedEffect, ListedEffects, ListedSpec,
};
use campfire_common::DeclaredName;
use campfire_declarations::{BookCx, BookError, Listed};
use campfire_script::{ApiBuilder, ApiVersion, CallError, Frame, Status, View};
use campfire_sim::Capability;
use campfire_stats::{ModifierAppliers, Way};
use campfire_values::{ModifierId, Number, PackageIndex};
use serde::Deserialize;

use crate::combat_effect::CombatEffect;

/// `attack = { modifier }`: gives its acting unit the unit it applies to as its attack target,
/// which it chases as an order's until the target dies or another order comes, while it holds the
/// modifier `modifier` of the action's package, as Zero Hour's Missile Defender locks its weapon
/// at its laser's target (04-capabilities/combat.md, An ability may give its unit a target).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AttackEffectData {
    pub modifier: DeclaredName,
}

/// A listed attack, its modifier resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct AttackEffectSpec {
    modifier: ModifierId,
}

impl Listed for AttackEffectData {
    type Set = ListedEffects;

    const KEY: &'static str = "attack";

    const STATUS: Status = Status::Runs(ApiVersion::FIRST);

    fn into_listed(self) -> Arc<dyn ListedEffect> {
        Arc::new(self)
    }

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
        false
    }

    fn rule(&self, _: &dyn EffectRuleCx) -> Result<(), BookError> {
        Ok(())
    }

    fn resolve(&self, cx: &mut dyn EffectResolveCx) -> Result<Arc<dyn ListedSpec>, EffectError> {
        let names = cx.names();
        let modifier = names.named::<ModifierId>((names.package(), self.modifier.as_str()))?;
        Ok(Arc::new(AttackEffectSpec { modifier }))
    }
}

impl ListedSpec for AttackEffectSpec {
    fn queue(&self, at: ListedAt, frame: &mut Frame, _: &View) -> Result<(), CallError> {
        frame.queue(CombatEffect::Attack {
            unit: at.unit(frame),
            modifier: self.modifier,
        });
        Ok(())
    }
}
