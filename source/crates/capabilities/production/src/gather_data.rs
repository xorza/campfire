use std::num::NonZeroU32;

use campfire_actions::{
    ActionKind, KindSection, KindSections, KindTakes, ListedSpec, PipelineField, Takes,
};
use campfire_common::DeclaredName;
use campfire_declarations::Listed;
use campfire_math::Distance;
use campfire_script::ApiBuilder;
use campfire_script::{ApiVersion, Status};
use campfire_sim::Capability;
use campfire_values::{FilterData, Number, Ranked, Stat};
use serde::{Deserialize, Serialize};

/// The section of an action of kind `gather`: the mode's player resource it gathers, the most a
/// trip carries, what each windup takes of it, the whole trip's when absent, how far from its node
/// it looks for another, none when absent, how long its worker stands at a drop-off before its load
/// joins its player's, no time when absent, the stat of the mode whose whole part its worker's
/// player gains beside each load of it, none when absent, and the filters, in order, of the units
/// of its player a worker with nowhere to go regroups at, none when absent
/// (04-capabilities/actions.md, Each kind owns its section; 04-capabilities/production.md, A
/// gatherer's delivery may take a bonus; 04-capabilities/production.md, A gatherer with nowhere to
/// go regroups).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GatherData {
    pub resource: DeclaredName,
    pub take: NonZeroU32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<NonZeroU32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bounce: Option<Distance>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deliver_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bonus: Option<Stat>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub regroup: Vec<FilterData>,
}

impl KindSection for GatherData {
    fn kind(&self) -> ActionKind {
        ActionKind::Gather
    }

    /// Navigation walks a gatherer between its node and its drop-off.
    fn needs(&self) -> &'static [Capability] {
        &[Capability::Production, Capability::Navigation]
    }

    /// A gather aims at a node within its range in meters, a trip takes its windup, and it pays
    /// nothing.
    fn takes(&self) -> KindTakes {
        KindTakes::NONE
            .with(
                Takes::Must,
                &[PipelineField::Range, PipelineField::WindupMs],
            )
            .with(Takes::May, &[PipelineField::Passive])
    }

    fn numbers(&self) -> Vec<&Ranked<Number>> {
        Vec::new()
    }

    fn resolves(&self) -> Option<Box<dyn ListedSpec>> {
        None
    }
}

impl Listed for GatherData {
    type Set = KindSections;

    const KEY: &'static str = ActionKind::Gather.name();

    const STATUS: Status = Status::Runs(ApiVersion::FIRST);

    fn api(_: &mut ApiBuilder<'_>) {}
}
