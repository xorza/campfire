use std::sync::Arc;

use campfire_actions::{
    ActionTarget, EffectData, EffectError, EffectResolveCx, EffectRuleCx, EffectTo, ListedAt,
    ListedEffect, ListedEffects, ListedSpec,
};
use campfire_common::DeclaredName;
use campfire_declarations::{BookError, Listed};
use campfire_math::{Num, Vec3};
use campfire_navigation::FlightData;
use campfire_script::{ApiBuilder, ApiVersion, CallError, Frame, Status, View};
use campfire_sim::Capability;
use campfire_values::{Named, Number, TypeScope, UnitType};
use serde::Deserialize;

use crate::airfields_effect::AirfieldsEffect;
use crate::error::RunError;
use crate::formation_data::FormationData;

/// `run = { unit_type, lead, formation }`: aircraft of the type `unit_type` of the action's
/// package, a winged flier, fly in from the play area's edge nearest the acting unit, `lead`
/// meters back, toward the point the list reached or the unit it applies to, in their
/// `formation`, and fly on off the map, as Zero Hour's `DeliverPayloadNugget` makes its
/// transports (strikes-from-the-air.md, A run is an effect of airfields). It gives scripts no
/// call, as a spawn gives none.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunEffectData {
    pub unit_type: DeclaredName,
    #[serde(default)]
    pub lead: Num,
    #[serde(default)]
    pub formation: FormationData,
}

/// A listed run, its type resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RunEffectSpec {
    unit_type: UnitType,
    lead: Num,
    formation: FormationData,
}

impl Listed for RunEffectData {
    type Set = ListedEffects;

    const KEY: &'static str = "run";

    const STATUS: Status = Status::Runs(ApiVersion::FIRST);

    fn into_listed(self) -> Arc<dyn ListedEffect> {
        Arc::new(self)
    }

    fn api(_: &mut ApiBuilder<'_>) {}
}

impl ListedEffect for RunEffectData {
    fn needs(&self) -> Option<Capability> {
        Some(Capability::Airfields)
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
        true
    }

    /// The rules of a run: its type is a unit type of the action's package that flies on wings,
    /// and its lead and its spacing lie from 0 to the world's bound.
    fn rule(&self, cx: &dyn EffectRuleCx) -> Result<(), BookError> {
        let flying = cx.package_type(&self.unit_type);
        let Some(flying) = flying.filter(|unit| !unit.delivers()) else {
            return Err(cx.unknown(UnitType::NAMES, &self.unit_type));
        };
        let flight = flying.section::<FlightData>();
        if flight.and_then(FlightData::wings).is_none() {
            return Err(cx.at().broken(RunError::Wings(self.unit_type.clone())));
        }
        let within = |meters: Num| Num::ZERO <= meters && meters <= Vec3::BOUND;
        if !within(self.lead) || !within(self.formation.spacing) {
            return Err(cx.at().broken(RunError::Reach));
        }
        Ok(())
    }

    fn resolve(&self, cx: &mut dyn EffectResolveCx) -> Result<Arc<dyn ListedSpec>, EffectError> {
        Ok(Arc::new(RunEffectSpec {
            unit_type: cx.names().named::<UnitType>((
                TypeScope::of_package(cx.names().package()),
                self.unit_type.as_str(),
            ))?,
            lead: self.lead,
            formation: self.formation,
        }))
    }
}

impl ListedSpec for RunEffectSpec {
    /// Queues the run from where the acting unit stands toward the point the list reached, or the
    /// unit it applies to, for the caster's allegiance as its action began; none for an acting
    /// unit gone, which has no place to fly from, as a spawn to the source of a caster gone
    /// spawns nothing.
    fn queue(&self, at: ListedAt, frame: &mut Frame, view: &View) -> Result<(), CallError> {
        let Some(source) = frame.acting().and_then(|id| view.row(id)) else {
            return Ok(());
        };
        let target = match (at.to, at.reached) {
            (EffectTo::Reached, ActionTarget::Point(point)) => point,
            _ => {
                view.row(at.unit())
                    .expect("a list reaches a unit the view holds")
                    .position
            }
        };
        let side = frame
            .allegiance()
            .expect("an action's list runs for its caster's allegiance");
        frame.queue(AirfieldsEffect::Run {
            unit_type: self.unit_type,
            lead: self.lead,
            formation: self.formation,
            side,
            source: source.position,
            target,
        });
        Ok(())
    }
}
