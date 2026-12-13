use std::sync::Arc;

use campfire_actions::{
    ActionKind, KindSection, KindSections, KindTakes, ListedSpec, PipelineField, Takes,
};
use campfire_declarations::Listed;
use campfire_script::{ApiBuilder, ApiVersion, Status};
use campfire_sim::Capability;
use campfire_values::{Number, Ranked};
use serde::{Deserialize, Serialize};

/// The section of an action of kind `drop`, which a run's aircraft casts at its target at each
/// drop: it has no field of its own. It runs from no slot, at once, so it takes a script, params,
/// the `on_resolve` list and a delivery with its `on_hit` and `on_end` alone, the delivery setting
/// out from the aircraft as a bomb or a missile leaves it (strikes-from-the-air.md, A drop is an
/// action cast at the run's target).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(
    clippy::empty_structs_with_brackets,
    reason = "serde reads a struct of braces from a table, and a unit struct from no value"
)]
pub struct DropActionData {}

impl KindSection for DropActionData {
    fn kind(&self) -> ActionKind {
        ActionKind::Drop
    }

    fn needs(&self) -> &'static [Capability] {
        &[Capability::Airfields]
    }

    fn takes(&self) -> KindTakes {
        KindTakes::NONE.with(
            Takes::May,
            &[
                PipelineField::Script,
                PipelineField::Params,
                PipelineField::OnResolve,
                PipelineField::Delivery,
                PipelineField::OnHit,
                PipelineField::OnEnd,
            ],
        )
    }

    fn numbers(&self) -> Vec<&Ranked<Number>> {
        Vec::new()
    }

    fn resolves(&self) -> Option<Arc<dyn ListedSpec>> {
        None
    }
}

impl Listed for DropActionData {
    type Set = KindSections;

    const KEY: &'static str = ActionKind::Drop.name();

    const STATUS: Status = Status::Runs(ApiVersion::FIRST);

    fn into_listed(self) -> Arc<dyn KindSection> {
        Arc::new(self)
    }

    fn api(_: &mut ApiBuilder<'_>) {}
}
