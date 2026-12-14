use std::num::NonZeroU32;

use campfire_actions::{
    ActionKind, KindSection, KindSections, KindTakes, ListedSpec, PipelineField, Takes,
};
use campfire_common::DeclaredName;
use campfire_declarations::Listed;
use campfire_script::ApiBuilder;
use campfire_script::{ApiVersion, Status};
use campfire_sim::Capability;
use campfire_values::{Number, Ranked, Share};
use serde::{Deserialize, Serialize};

use crate::build_start::BuildStart;
use crate::construct_data::ConstructData;
use crate::placement_data::PlacementData;
use crate::requires_data::RequiresData;

/// The section of an action of kind `build`: the unit type of its package it places, what its
/// player must hold for it to start, how its site grows, when it starts, as its builder arrives by
/// default, the share of its life pool's maximum its site starts with, the share of the player
/// resources it paid that a cancel returns, all when absent, where it may place its box, and the
/// time after its placing that its building dies, `life_ms`, as a timed spawn's `dies`, none for a
/// building that lasts (04-capabilities/actions.md, Each kind owns its section;
/// 04-capabilities/production.md, A start becomes its tunnel).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuildData {
    pub unit_type: DeclaredName,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub requires: Option<RequiresData>,
    pub construct: ConstructData,
    #[serde(default)]
    pub start: BuildStart,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_life: Option<Share>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cancel_refund: Option<Share>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub placement: Option<PlacementData>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub life_ms: Option<NonZeroU32>,
}

impl KindSection for BuildData {
    fn kind(&self) -> ActionKind {
        ActionKind::Build
    }

    /// Navigation tests a build's box for room and walks its builder.
    fn needs(&self) -> &'static [Capability] {
        &[Capability::Production, Capability::Navigation]
    }

    /// A build aims at a point within its range in meters, and its windup is its site's time; one
    /// that starts as it is ordered and grows alone, whose builder never comes to its site, may
    /// reach anywhere (04-capabilities/production.md, A power that constructs is a build).
    fn takes(&self) -> KindTakes {
        let range = if self.start == BuildStart::Order && self.construct == ConstructData::Alone {
            Takes::May
        } else {
            Takes::Must
        };
        KindTakes::NONE
            .with(range, &[PipelineField::Range])
            .with(Takes::Must, &[PipelineField::WindupMs])
            .with(
                Takes::May,
                &[
                    PipelineField::CooldownMs,
                    PipelineField::CooldownHolder,
                    PipelineField::CooldownOf,
                    PipelineField::Cost,
                    PipelineField::Passive,
                ],
            )
    }

    fn numbers(&self) -> Vec<&Ranked<Number>> {
        Vec::new()
    }

    fn resolves(&self) -> Option<Box<dyn ListedSpec>> {
        None
    }
}

impl Listed for BuildData {
    type Set = KindSections;

    const KEY: &'static str = ActionKind::Build.name();

    const STATUS: Status = Status::Runs(ApiVersion::FIRST);

    fn api(_: &mut ApiBuilder<'_>) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_build_that_starts_as_it_is_ordered_and_grows_alone_may_reach_anywhere() {
        let build = |construct, start| BuildData {
            unit_type: DeclaredName::new("depot").unwrap(),
            requires: None,
            construct,
            start,
            start_life: None,
            cancel_refund: None,
            placement: None,
            life_ms: None,
        };
        let cases = [
            (ConstructData::Alone, BuildStart::Order, false),
            (ConstructData::Alone, BuildStart::Arrival, true),
            (ConstructData::Builder, BuildStart::Order, true),
            (ConstructData::Builder, BuildStart::Arrival, true),
        ];
        for (construct, start, metered) in cases {
            let takes = build(construct.clone(), start).takes();
            assert_eq!(takes.metered(), metered, "{construct:?} {start:?}");
            assert_eq!(takes.of(PipelineField::WindupMs), Takes::Must);
        }
    }
}
