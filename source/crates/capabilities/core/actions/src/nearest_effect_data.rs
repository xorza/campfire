use campfire_codec::{TomlError, TomlTable, TomlValue};
use campfire_common::DeclaredName;
use campfire_declarations::{BookError, Listed, ReadValue, SectionReaders};
use campfire_math::{Distance, Num, Vec3};
use campfire_names::Filter;
use campfire_script::{ApiBuilder, ApiVersion, CallError, Frame, NearQuery, Status, View};
use campfire_sim::Capability;
use campfire_values::{FilterData, Number};
use serde::Deserialize;
use serde::de::Error;

use crate::action_target::ActionTarget;
use crate::listed_effect::applied_list::AppliedList;
use crate::listed_effect::effect_data::EffectData;
use crate::listed_effect::error::{EffectError, EffectRule};
use crate::listed_effect::listed_spec::{ListedAt, ListedSpec};
use crate::listed_effect::{EffectResolveCx, EffectRuleCx, ListedEffect, ListedEffects};

/// `nearest = { reach, affects, then }`: the `then` list at the nearest living target, but the
/// unit it applies to, that `reach` from the edge of that unit's body reaches, as a weapon's range
/// does, and that `affects` selects relative to the acting unit's allegiance, by exact distance
/// between centers, the lower stable id on a tie; nothing when there is none, as Zero Hour's
/// `getClosestObject` finds one object about another (04-capabilities/actions.md, An effect may
/// reach the nearest unit).
#[derive(Debug)]
pub struct NearestEffectData {
    pub reach: Num,
    pub affects: FilterData,
    pub then: Vec<EffectData>,
}

/// The fields of a `nearest`'s table beside its list.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct NearestFields {
    reach: Num,
    affects: FilterData,
}

/// A listed `nearest`, its names resolved.
#[derive(Debug)]
struct NearestEffectSpec {
    reach: Distance,
    affects: Filter,
    then: AppliedList,
}

impl NearestEffectData {
    /// The key of its list.
    const THEN: &'static str = "then";
}

/// Its list read with the release's readers, which read its effects.
impl ReadValue for NearestEffectData {
    fn read_value(value: TomlValue, readers: &SectionReaders) -> Result<Self, TomlError> {
        let mut table = value.read::<TomlTable>()?;
        let Some(then) = table.take_value(Self::THEN) else {
            return Err(TomlError::missing_field(Self::THEN));
        };
        let then = EffectData::read_list(then, readers)?;
        let NearestFields { reach, affects } = table.read()?;
        Ok(Self {
            reach,
            affects,
            then,
        })
    }

    /// None: a `nearest` is a member of an action's list, which no mode's default gives.
    fn fields() -> &'static [&'static str] {
        &[]
    }
}

impl Listed for NearestEffectData {
    type Set = ListedEffects;

    const KEY: &'static str = "nearest";

    const STATUS: Status = Status::Runs(ApiVersion::FIRST);

    fn api(_: &mut ApiBuilder<'_>) {}
}

impl ListedEffect for NearestEffectData {
    fn needs(&self) -> Option<Capability> {
        None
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
        self.then.iter().collect()
    }

    fn takes_point(&self) -> bool {
        false
    }

    /// Its reach lies above 0, within the world's bound, and its list's rules hold.
    fn rule(&self, cx: &dyn EffectRuleCx) -> Result<(), BookError> {
        if self.reach <= Num::ZERO || self.reach > Vec3::BOUND {
            return Err(cx.fail(EffectRule::NearestReach));
        }
        cx.applied(&self.then)
    }

    fn resolve(&self, cx: &mut dyn EffectResolveCx) -> Result<Box<dyn ListedSpec>, EffectError> {
        Ok(Box::new(NearestEffectSpec {
            reach: Distance::new(self.reach).expect("the rule refuses a reach of 0 or less"),
            affects: cx.names().filter(&self.affects)?,
            then: cx.applied(&self.then)?,
        }))
    }
}

impl ListedSpec for NearestEffectSpec {
    /// Queues its list at the nearest target about the unit, as `view` reads them; a unit the
    /// view does not hold, as a unit gone, or a call of no allegiance, reaches none.
    fn queue(&self, at: ListedAt, frame: &mut Frame, view: &View) -> Result<(), CallError> {
        let (Some(of), Some(allegiance)) =
            (view.row_index(at.unit()), frame.running().allegiance())
        else {
            return Ok(());
        };
        let query = NearQuery {
            team: allegiance.team,
            radius: self.reach,
            filter: &self.affects,
        };
        match view.nearest_to(of, query, |_, row| row != of) {
            Some(nearest) => self.then.queue(ActionTarget::Unit(nearest.id), frame, view),
            None => Ok(()),
        }
    }
}
