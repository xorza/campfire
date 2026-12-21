use campfire_actions::{
    ActionTarget, Amount, EffectData, EffectError, EffectResolveCx, EffectRuleCx, EffectTo,
    ListedAt, ListedEffect, ListedEffects, ListedSpec,
};
use campfire_common::{DeclaredName, Ticks};
use campfire_declarations::{BookError, Listed};
use campfire_math::{Distance, Num, Vec3};
use campfire_script::{ApiBuilder, ApiVersion, CallError, Frame, Status, View};
use campfire_sim::Capability;
use campfire_values::Number;
use serde::Deserialize;

use crate::error::GuardError;
use crate::guard::{GuardSpan, GuardSweep, GuardTargets};
use crate::orders_effect::OrdersEffect;
use crate::unit_order::UnitOrder;

/// `sweep = { reach, scan_ms }`: the acting unit sweeps the point its list reached, or the unit it
/// applies to: it walks there and takes every target its type's scan takes within `reach` of it,
/// scanning each `scan_ms`, until a scan finds nothing with it back there
/// (04-capabilities/control.md, A guard may sweep an area).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SweepEffectData {
    pub reach: Num,
    pub scan_ms: Number,
}

/// A listed sweep, its numbers resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SweepEffectSpec {
    reach: Distance,
    scan: Amount,
}

impl Listed for SweepEffectData {
    type Set = ListedEffects;

    const KEY: &'static str = "sweep";

    const STATUS: Status = Status::Runs(ApiVersion::FIRST);

    fn api(_: &mut ApiBuilder<'_>) {}
}

impl ListedEffect for SweepEffectData {
    fn needs(&self) -> Option<Capability> {
        Some(Capability::Orders)
    }

    fn numbers(&self) -> Vec<&Number> {
        vec![&self.scan_ms]
    }

    fn durations(&self) -> Vec<&Number> {
        vec![&self.scan_ms]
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

    /// Its reach lies from 0 to the world's bound.
    fn rule(&self, cx: &dyn EffectRuleCx) -> Result<(), BookError> {
        if !(Num::ZERO..=Vec3::BOUND).contains(&self.reach) {
            return Err(cx.at().rule(GuardError::Reach));
        }
        Ok(())
    }

    fn resolve(&self, cx: &mut dyn EffectResolveCx) -> Result<Box<dyn ListedSpec>, EffectError> {
        Ok(Box::new(SweepEffectSpec {
            reach: Distance::new(self.reach).expect("its rule holds its reach at least 0"),
            scan: cx.amount(&self.scan_ms)?,
        }))
    }
}

impl ListedSpec for SweepEffectSpec {
    /// Queues the sweep of the acting unit about the point the list reached, or the unit it
    /// applies to, at least a tick between its scans; none for an acting unit gone.
    fn queue(&self, at: ListedAt, frame: &mut Frame, view: &View) -> Result<(), CallError> {
        if frame
            .running()
            .acting()
            .and_then(|id| view.row(id))
            .is_none()
        {
            return Ok(());
        }
        let point = match (at.to, at.reached) {
            (EffectTo::Reached, ActionTarget::Point(point)) => point,
            _ => {
                view.row(at.unit())
                    .expect("a list reaches a unit the view holds")
                    .position
            }
        };
        let sweep = GuardSweep {
            reach: self.reach,
            scan: self.scan.duration(frame, view.rate()).max(Ticks::ONE),
        };
        frame.queue(OrdersEffect(UnitOrder::Guard {
            x: point.x,
            z: point.z,
            targets: GuardTargets::All,
            span: GuardSpan::Sweep(sweep),
        }));
        Ok(())
    }
}
