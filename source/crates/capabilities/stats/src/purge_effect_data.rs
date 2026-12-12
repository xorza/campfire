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
use campfire_values::{Number, Tag};
use serde::Deserialize;

use crate::stats_effect::StatsEffect;

/// `purge = { tag }`: the modifiers that grant the tag, of no engine's tag.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PurgeEffectData {
    pub tag: DeclaredName,
}

/// A listed purge, its tag resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PurgeEffectSpec {
    tag: Tag,
}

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
        if cx.engine_tag(&self.tag) {
            return Err(cx.fail(EffectRule::EngineTag(self.tag.clone())));
        }
        Ok(())
    }

    fn resolve(&self, cx: &mut dyn EffectResolveCx) -> Result<Arc<dyn ListedSpec>, EffectError> {
        Ok(Arc::new(PurgeEffectSpec {
            tag: cx.names().named::<Tag>(self.tag.as_str())?,
        }))
    }
}

impl ListedSpec for PurgeEffectSpec {
    fn queue(&self, at: ListedAt, frame: &mut Frame, _: &View) -> Result<(), CallError> {
        frame.queue(StatsEffect::Purge {
            carrier: at.unit(frame),
            tag: self.tag,
        });
        Ok(())
    }
}
