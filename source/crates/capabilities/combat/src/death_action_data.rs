use std::sync::Arc;

use campfire_actions::{
    ActionKind, KindSection, KindSections, KindTakes, ListedSpec, PipelineField, Takes,
};
use campfire_common::DeclaredName;
use campfire_declarations::Listed;
use campfire_script::ApiBuilder;
use campfire_script::{ApiVersion, Status};
use campfire_sim::Capability;
use campfire_values::{Number, Ranked};
use serde::{Deserialize, Serialize};

/// The section of an action of kind `death`, which its unit's type runs as the unit dies: the
/// death kinds it runs for, `deaths`, every kind when empty. It sits in no slot, so it takes a
/// script, params and the `on_resolve` list alone (04-capabilities/combat.md, A death action
/// tests its unit and its killer; 04-capabilities/combat.md, A death action may test the kind).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeathActionData {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub deaths: Vec<DeclaredName>,
}

impl KindSection for DeathActionData {
    fn kind(&self) -> ActionKind {
        ActionKind::Death
    }

    fn needs(&self) -> &'static [Capability] {
        &[Capability::Combat]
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

impl Listed for DeathActionData {
    type Set = KindSections;

    const KEY: &'static str = ActionKind::Death.name();

    const STATUS: Status = Status::Runs(ApiVersion::FIRST);

    fn into_listed(self) -> Arc<dyn KindSection> {
        Arc::new(self)
    }

    fn api(_: &mut ApiBuilder<'_>) {}
}
