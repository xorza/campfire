use std::sync::Arc;

use campfire_codec::{TomlError, TomlTable, TomlValue};
use campfire_common::DeclaredName;
use campfire_declarations::{BookError, Listed, ReadValue, SectionReaders};
use campfire_math::Num;
use campfire_names::Filter;
use campfire_script::{ApiBuilder, ApiVersion, CallError, Frame, ScriptCall, Status, View};
use campfire_sim::Capability;
use campfire_values::{Number, TagFilterData};
use serde::Deserialize;
use serde::de::Error;

use crate::amount::Amount;
use crate::listed_effect::applied_list::AppliedList;
use crate::listed_effect::effect_data::EffectData;
use crate::listed_effect::error::EffectError;
use crate::listed_effect::listed_spec::{ListedAt, ListedSpec};
use crate::listed_effect::{EffectResolveCx, EffectRuleCx, ListedEffect, ListedEffects};

/// `first = [{ when, chance, then }]`: the `then` list of the first case whose `when` holds on
/// the unit it applies to, by that unit's tags, and whose `chance` draws, from the acting unit's
/// sequence; a case of no chance always draws, and one of a chance of 1 or more too
/// (04-capabilities/actions.md, The first case that holds).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FirstEffectData(pub Vec<FirstCaseData>);

/// A case of a `first`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FirstCaseData {
    pub when: Option<TagFilterData>,
    pub chance: Option<Number>,
    pub then: Vec<EffectData>,
}

/// The fields of a case's table beside its list.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CaseFields {
    when: Option<TagFilterData>,
    chance: Option<Number>,
}

/// A listed `first`, its cases resolved.
#[derive(Debug, Clone)]
struct FirstEffectSpec(Box<[FirstCaseSpec]>);

/// A case of a listed `first`, its names resolved.
#[derive(Debug, Clone)]
struct FirstCaseSpec {
    when: Option<Filter>,
    chance: Option<Amount>,
    then: AppliedList,
}

impl FirstCaseData {
    /// The key of a case's list.
    const THEN: &'static str = "then";
}

/// Its cases' lists read with the release's readers, which read their effects.
impl ReadValue for FirstEffectData {
    fn read_value(value: TomlValue, readers: &SectionReaders) -> Result<Self, TomlError> {
        let tables = value.read::<Vec<TomlTable>>()?;
        let cases = tables.into_iter().map(|mut table| {
            let Some(then) = table.take_value(FirstCaseData::THEN) else {
                return Err(TomlError::missing_field(FirstCaseData::THEN));
            };
            let then = EffectData::read_list(then, readers)?;
            let CaseFields { when, chance } = table.read()?;
            Ok(FirstCaseData { when, chance, then })
        });
        Ok(Self(cases.collect::<Result<_, TomlError>>()?))
    }

    /// None: a `first` is a member of an action's list, which no mode's default gives.
    fn fields() -> &'static [&'static str] {
        &[]
    }
}

impl Listed for FirstEffectData {
    type Set = ListedEffects;

    const KEY: &'static str = "first";

    const STATUS: Status = Status::Runs(ApiVersion::FIRST);

    fn into_listed(self) -> Arc<dyn ListedEffect> {
        Arc::new(self)
    }

    fn api(_: &mut ApiBuilder<'_>) {}
}

impl ListedEffect for FirstEffectData {
    fn needs(&self) -> Option<Capability> {
        None
    }

    fn numbers(&self) -> Vec<&Number> {
        self.0
            .iter()
            .filter_map(|case| case.chance.as_ref())
            .collect()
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
        self.0.iter().flat_map(|case| &case.then).collect()
    }

    fn takes_point(&self) -> bool {
        false
    }

    fn rule(&self, cx: &dyn EffectRuleCx) -> Result<(), BookError> {
        self.0.iter().try_for_each(|case| cx.applied(&case.then))
    }

    fn resolve(&self, cx: &mut dyn EffectResolveCx) -> Result<Arc<dyn ListedSpec>, EffectError> {
        let cases = self.0.iter().map(|case| {
            let when = case
                .when
                .as_ref()
                .map(|when| cx.names().filter(when.filter()));
            Ok(FirstCaseSpec {
                when: when.transpose()?,
                chance: cx.amount_if(case.chance.as_ref())?,
                then: cx.applied(&case.then)?,
            })
        });
        Ok(Arc::new(FirstEffectSpec(
            cases.collect::<Result<_, EffectError>>()?,
        )))
    }
}

impl ListedSpec for FirstEffectSpec {
    /// Queues the list of the first case that holds on the unit, as `view` reads its tags; a unit
    /// the view does not hold, as a unit gone, takes none.
    fn queue(&self, at: ListedAt, frame: &mut Frame, view: &View) -> Result<(), CallError> {
        let Some(row) = view.row(at.unit(frame)) else {
            return Ok(());
        };
        for case in &self.0 {
            if case
                .when
                .is_some_and(|when| !when.selects_tags(row.tags.tags))
            {
                continue;
            }
            if let Some(chance) = case.chance {
                let chance = chance.number(frame).min(Num::ONE);
                let call = frame.extension_mut::<ScriptCall>();
                if !call.expect("every match with lists draws").chance(chance) {
                    continue;
                }
            }
            return case.then.queue(at.reached, frame, view);
        }
        Ok(())
    }
}
