use std::sync::Arc;

use campfire_actions::{
    EffectData, EffectError, EffectResolveCx, EffectRule, EffectRuleCx, ListedAt, ListedEffect,
    ListedEffects, ListedSpec,
};
use campfire_common::DeclaredName;
use campfire_declarations::{BookError, Listed};
use campfire_script::{ApiBuilder, CallError, Frame, MemberDecl, View};
use campfire_script::{ApiVersion, Status};
use campfire_sim::Capability;
use campfire_values::{ModifierId, Number, Tag};
use serde::Deserialize;

use crate::purged::Purged;
use crate::stats_effect::StatsEffect;

/// `purge = { tag }` or `purge = { modifier }`: the modifiers that grant the tag, of no engine's
/// tag, or the modifier of its package of that id (04-capabilities/actions.md, A purge spares what
/// is held; 04-capabilities/actions.md, A purge may name its modifier).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum PurgeEffectData {
    Tag(DeclaredName),
    Modifier(DeclaredName),
}

/// A listed purge, its name resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PurgeEffectSpec(Purged);

impl Listed for PurgeEffectData {
    type Set = ListedEffects;

    const KEY: &'static str = "purge";

    const STATUS: Status = Status::Runs(ApiVersion::FIRST);

    fn into_listed(self) -> Arc<dyn ListedEffect> {
        Arc::new(self)
    }

    fn api(api: &mut ApiBuilder<'_>) {
        api.plan(MemberDecl::call(
            "purge",
            &[&["unit", "tag"]],
            "ends every modifier on `unit` that grants `tag`",
        ));
    }
}

impl ListedEffect for PurgeEffectData {
    fn needs(&self) -> Option<Capability> {
        Some(Capability::Stats)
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

    fn rule(&self, cx: &dyn EffectRuleCx) -> Result<(), BookError> {
        match self {
            Self::Tag(tag) if cx.engine_tag(tag) => {
                Err(cx.fail(EffectRule::EngineTag(tag.clone())))
            }
            Self::Tag(_) | Self::Modifier(_) => Ok(()),
        }
    }

    fn resolve(&self, cx: &mut dyn EffectResolveCx) -> Result<Arc<dyn ListedSpec>, EffectError> {
        let names = cx.names();
        Ok(Arc::new(PurgeEffectSpec(match self {
            Self::Tag(tag) => Purged::Tag(names.named::<Tag>(tag.as_str())?),
            Self::Modifier(id) => {
                Purged::Modifier(names.named::<ModifierId>((names.package(), id.as_str()))?)
            }
        })))
    }
}

impl ListedSpec for PurgeEffectSpec {
    fn queue(&self, at: ListedAt, frame: &mut Frame, _: &View) -> Result<(), CallError> {
        frame.queue(StatsEffect::Purge {
            carrier: at.unit(),
            ends: self.0,
        });
        Ok(())
    }
}
