use std::sync::Arc;

use campfire_actions::{
    EffectData, EffectError, EffectResolveCx, EffectRuleCx, ListedAt, ListedEffect, ListedEffects,
    ListedSpec,
};
use campfire_common::DeclaredName;
use campfire_declarations::{BookError, Listed};
use campfire_script::{
    ApiBuilder, ApiVersion, CallError, Ctx, Frame, MemberDecl, Status, Unit, View,
};
use campfire_sim::Capability;
use campfire_values::{Allegiance, Number, Team};
use serde::Deserialize;

use crate::interaction_effect::InteractionEffect;

/// `capture = { team }`: gives the unit it applies to the side its list acts for, its caster's
/// owner and team as its action began, or the mode's team `team` with no player when that is
/// given; nothing to a unit of that side already, or to a container of `capture`, which takes its
/// riders' side (capture-hack-and-sabotage.md, A capture is an effect;
/// capture-hack-and-sabotage.md, A pilot's death leaves its vehicle to any infantry).
/// `ctx.capture(unit, by)` gives `unit` the side of `by`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaptureEffectData {
    pub team: Option<DeclaredName>,
}

/// A listed capture, its team resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct CaptureEffectSpec {
    team: Option<Team>,
}

impl Listed for CaptureEffectData {
    type Set = ListedEffects;

    const KEY: &'static str = "capture";

    const STATUS: Status = Status::Runs(ApiVersion::FIRST);

    fn into_listed(self) -> Arc<dyn ListedEffect> {
        Arc::new(self)
    }

    fn api(api: &mut ApiBuilder<'_>) {
        let capture = MemberDecl::call(
            "capture",
            &[&["unit", "by"]],
            "gives `unit` the side of `by`, its player and team; nothing to a unit of that side, \
             or to a container that takes its riders' side",
        );
        api.call(capture, |ctx: &mut Ctx, unit: Unit, by: Unit| {
            let side = by.read(|row| Allegiance {
                team: row.team,
                owner: row.owner,
            })?;
            ctx.queue(InteractionEffect::Capture {
                unit: unit.id,
                side,
            })
        });
    }
}

impl ListedEffect for CaptureEffectData {
    fn needs(&self) -> Option<Capability> {
        Some(Capability::Interaction)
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

    fn resolve(&self, cx: &mut dyn EffectResolveCx) -> Result<Arc<dyn ListedSpec>, EffectError> {
        let team = self.team.as_ref();
        let team = team.map(|team| cx.names().named::<Team>(team.as_str()));
        Ok(Arc::new(CaptureEffectSpec {
            team: team.transpose()?,
        }))
    }
}

impl ListedSpec for CaptureEffectSpec {
    fn queue(&self, at: ListedAt, frame: &mut Frame, _: &View) -> Result<(), CallError> {
        let side = match self.team {
            Some(team) => Allegiance { team, owner: None },
            None => frame
                .allegiance()
                .expect("an action's list runs for its caster's allegiance"),
        };
        frame.queue(InteractionEffect::Capture {
            unit: at.unit(frame),
            side,
        });
        Ok(())
    }
}
