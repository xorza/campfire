use campfire_actions::{
    EffectData, EffectError, EffectResolveCx, EffectRuleCx, ListedAt, ListedEffect, ListedEffects,
    ListedSpec,
};
use campfire_common::DeclaredName;
use campfire_declarations::{BookError, Listed};
use campfire_script::{
    ApiBuilder, ApiVersion, CallError, Ctx, Frame, MemberDecl, RoleSet, Status, Unit, View,
};
use campfire_sim::Capability;
use campfire_values::Number;
use serde::Deserialize;

use crate::combat_effect::CombatEffect;

/// `kill = {}`: takes the life of the unit it applies to whole, through any armor and shield, so
/// it dies as the deaths next find it, with no killer, as Zero Hour's `Object::kill` deals its
/// most life with `m_kill` and no source (04-capabilities/combat.md, A kill is an effect). It
/// declares the mode's call `ctx.kill`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(
    clippy::empty_structs_with_brackets,
    reason = "serde reads a struct of braces from a table, and a unit struct from no value"
)]
pub struct KillEffectData {}

impl Listed for KillEffectData {
    type Set = ListedEffects;

    const KEY: &'static str = "kill";

    const STATUS: Status = Status::Runs(ApiVersion::FIRST);

    fn api(api: &mut ApiBuilder<'_>) {
        let kill = MemberDecl::call(
            "kill",
            &[&["unit"]],
            "takes `unit`'s life whole: it dies as the next tick's deaths find it, with no killer; \
             nothing for a unit that does not live",
        )
        .roles(RoleSet::MODE);
        api.call(kill, |ctx: &mut Ctx, unit: Unit| {
            ctx.queue(CombatEffect::Kill { unit: unit.id })
        });
    }
}

impl ListedEffect for KillEffectData {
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

    fn resolve(&self, _: &mut dyn EffectResolveCx) -> Result<Box<dyn ListedSpec>, EffectError> {
        Ok(Box::new(*self))
    }
}

impl ListedSpec for KillEffectData {
    fn queue(&self, at: ListedAt, frame: &mut Frame, _: &View) -> Result<(), CallError> {
        frame.queue(CombatEffect::Kill { unit: at.unit() });
        Ok(())
    }
}
