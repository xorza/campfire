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
use campfire_values::{Allegiance, Number};
use serde::Deserialize;

use crate::interaction_effect::InteractionEffect;

/// `capture = {}`: gives the unit it applies to the side its list acts for, its caster's owner
/// and team as its action began; nothing to a unit of that side already, or to a container of
/// `capture`, which takes its riders' side (capture-hack-and-sabotage.md, A capture
/// is an effect). `ctx.capture(unit, by)` gives `unit` the side of `by`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(
    clippy::empty_structs_with_brackets,
    reason = "serde reads a struct of braces from a table, and a unit struct from no value"
)]
pub struct CaptureEffectData {}

/// A listed capture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct CaptureEffectSpec;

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

    fn resolve(&self, _: &mut dyn EffectResolveCx) -> Result<Arc<dyn ListedSpec>, EffectError> {
        Ok(Arc::new(CaptureEffectSpec))
    }
}

impl ListedSpec for CaptureEffectSpec {
    fn queue(&self, at: ListedAt, frame: &mut Frame, _: &View) -> Result<(), CallError> {
        let side = frame
            .allegiance()
            .expect("an action's list runs for its caster's allegiance");
        frame.queue(InteractionEffect::Capture {
            unit: at.unit(frame),
            side,
        });
        Ok(())
    }
}
