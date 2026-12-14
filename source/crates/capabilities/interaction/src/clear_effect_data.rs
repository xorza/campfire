use campfire_actions::{
    Amount, EffectData, EffectError, EffectResolveCx, EffectRuleCx, ListedAt, ListedEffect,
    ListedEffects, ListedSpec,
};
use campfire_common::DeclaredName;
use campfire_declarations::{BookError, Listed};
use campfire_names::Filter;
use campfire_script::{ApiBuilder, ApiVersion, CallError, Frame, Status, View};
use campfire_sim::Capability;
use campfire_values::{Number, TagFilterData};
use serde::Deserialize;

use crate::interaction_effect::InteractionEffect;

/// `clear = { count, riders }`: kills up to `count` of the riders of the unit it applies to that
/// the filter of tags `riders` selects, every rider it selects with no count, and every rider
/// with no filter, in the order they entered, each let out and its life taken whole, so it dies as
/// it comes out with no killer (04-capabilities/interaction.md, A hit may clear a container). It
/// gives scripts no call, as its filter is data.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClearEffectData {
    #[serde(default)]
    pub count: Option<Number>,
    #[serde(default)]
    pub riders: TagFilterData,
}

/// A listed clear, its filter resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ClearEffectSpec {
    count: Option<Amount>,
    riders: Filter,
}

impl Listed for ClearEffectData {
    type Set = ListedEffects;

    const KEY: &'static str = "clear";

    const STATUS: Status = Status::Runs(ApiVersion::FIRST);

    fn api(_: &mut ApiBuilder<'_>) {}
}

impl ListedEffect for ClearEffectData {
    fn needs(&self) -> Option<Capability> {
        Some(Capability::Interaction)
    }

    fn numbers(&self) -> Vec<&Number> {
        self.counts()
    }

    fn durations(&self) -> Vec<&Number> {
        Vec::new()
    }

    fn counts(&self) -> Vec<&Number> {
        self.count.iter().collect()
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
        Ok(Box::new(ClearEffectSpec {
            count: self
                .count
                .as_ref()
                .map(|count| cx.amount(count))
                .transpose()?,
            riders: cx.names().filter(self.riders.filter())?,
        }))
    }
}

impl ListedSpec for ClearEffectSpec {
    fn queue(&self, at: ListedAt, frame: &mut Frame, _: &View) -> Result<(), CallError> {
        let count = self.count.map_or(u32::MAX, |count| {
            let count = count.number(frame).to_int();
            let count = count.expect("the load holds a count whole");
            u32::try_from(count.max(0)).unwrap_or(u32::MAX)
        });
        frame.queue(InteractionEffect::Clear {
            container: at.unit(),
            count,
            riders: self.riders,
        });
        Ok(())
    }
}
