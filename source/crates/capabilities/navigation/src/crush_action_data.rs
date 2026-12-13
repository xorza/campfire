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

/// The section of an action of kind `crush`, which a crusher runs at a unit it drives over: it has
/// no field of its own. It runs from no slot, at once, so it takes a script, params and the
/// `on_resolve` list alone (04-capabilities/navigation.md, A crush is the crusher's action).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(
    clippy::empty_structs_with_brackets,
    reason = "serde reads a struct of braces from a table, and a unit struct from no value"
)]
pub struct CrushActionData {}

impl KindSection for CrushActionData {
    fn kind(&self) -> ActionKind {
        ActionKind::Crush
    }

    fn needs(&self) -> &'static [Capability] {
        &[Capability::Navigation]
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

    fn resolves(&self) -> Option<Arc<dyn ListedSpec>> {
        None
    }
}

impl Listed for CrushActionData {
    type Set = KindSections;

    const KEY: &'static str = ActionKind::Crush.name();

    const STATUS: Status = Status::Runs(ApiVersion::FIRST);

    fn into_listed(self) -> Arc<dyn KindSection> {
        Arc::new(self)
    }

    fn api(_: &mut ApiBuilder<'_>) {}
}
