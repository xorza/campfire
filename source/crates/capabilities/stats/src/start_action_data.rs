use std::sync::Arc;

use campfire_actions::{
    ActionKind, KindSection, KindSections, KindTakes, ListedSpec, PipelineField, Takes,
};
use campfire_declarations::Listed;
use campfire_script::ApiBuilder;
use campfire_script::{ApiVersion, Status};
use campfire_sim::Capability;
use campfire_values::{Number, Ranked};
use serde::{Deserialize, Serialize};

/// The section of an action of kind `start`, which a modifier's source, or its carrier for one of
/// no source, runs at its carrier as its instance starts: it has no field of its own. It runs from
/// no slot, at once, so it takes a script, params and the `on_resolve` list alone
/// (04-capabilities/stats.md, A modifier's start may cast an action).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(
    clippy::empty_structs_with_brackets,
    reason = "serde reads a struct of braces from a table, and a unit struct from no value"
)]
pub struct StartActionData {}

impl KindSection for StartActionData {
    fn kind(&self) -> ActionKind {
        ActionKind::Start
    }

    fn needs(&self) -> &'static [Capability] {
        &[Capability::Stats]
    }

    fn takes(&self) -> KindTakes {
        KindTakes::NONE.with(
            Takes::May,
            &[
                PipelineField::Script,
                PipelineField::Params,
                PipelineField::OnResolve,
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

impl Listed for StartActionData {
    type Set = KindSections;

    const KEY: &'static str = ActionKind::Start.name();

    const STATUS: Status = Status::Runs(ApiVersion::FIRST);

    fn into_listed(self) -> Arc<dyn KindSection> {
        Arc::new(self)
    }

    fn api(_: &mut ApiBuilder<'_>) {}
}
