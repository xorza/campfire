use campfire_actions::{
    ActionTarget, EffectData, EffectError, EffectResolveCx, EffectRuleCx, ListedAt, ListedEffect,
    ListedEffects, ListedSpec,
};
use campfire_common::DeclaredName;
use campfire_declarations::{BookError, Listed};
use campfire_math::{Distance, Num, Vec3};
use campfire_script::{ApiBuilder, ApiVersion, CallError, Frame, Status, View};
use campfire_sim::Capability;
use campfire_values::Number;
use serde::Deserialize;

use crate::error::WithdrawError;
use crate::orders_effect::OrdersEffect;
use crate::unit_order::UnitOrder;

/// `withdraw = { distance }`: the acting unit walks `distance` straight away from the unit or the
/// point its list reached, as a unit that set a charge on its target flees it; none of a list
/// that reached neither, or of a unit that stands on the point (04-capabilities/control.md, A
/// caster may withdraw from what it reached).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WithdrawEffectData {
    pub distance: Num,
}

/// A listed withdrawal, its distance checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct WithdrawEffectSpec {
    distance: Distance,
}

impl Listed for WithdrawEffectData {
    type Set = ListedEffects;

    const KEY: &'static str = "withdraw";

    const STATUS: Status = Status::Runs(ApiVersion::FIRST);

    fn api(_: &mut ApiBuilder<'_>) {}
}

impl ListedEffect for WithdrawEffectData {
    fn needs(&self) -> Option<Capability> {
        Some(Capability::Orders)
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

    /// Its distance lies past 0 and within the world's bound.
    fn rule(&self, cx: &dyn EffectRuleCx) -> Result<(), BookError> {
        if self.distance <= Num::ZERO || self.distance > Vec3::BOUND {
            return Err(cx.at().rule(WithdrawError::Distance));
        }
        Ok(())
    }

    fn resolve(&self, _: &mut dyn EffectResolveCx) -> Result<Box<dyn ListedSpec>, EffectError> {
        Ok(Box::new(WithdrawEffectSpec {
            distance: Distance::new(self.distance).expect("its rule holds its distance past 0"),
        }))
    }
}

impl ListedSpec for WithdrawEffectSpec {
    /// Queues the acting unit's move `distance` away from what the list reached, on the ground
    /// plane; none for an acting unit gone, a list that reached nothing, a reached unit gone, or
    /// a unit on the point it would walk away from.
    fn queue(&self, at: ListedAt, frame: &mut Frame, view: &View) -> Result<(), CallError> {
        let Some(acting) = frame.running().acting().and_then(|id| view.row(id)) else {
            return Ok(());
        };
        let from = match at.reached {
            ActionTarget::Point(point) => point,
            ActionTarget::Unit(id) => match view.row(id) {
                Some(row) => row.position,
                None => return Ok(()),
            },
            ActionTarget::None => return Ok(()),
        };
        let Some(away) = from.ground_offset(acting.position).normalized() else {
            return Ok(());
        };
        let to = acting.position + away * self.distance.get();
        frame.queue(OrdersEffect(UnitOrder::Move {
            x: to.x,
            z: to.z,
            party: None,
            pace: None,
        }));
        Ok(())
    }
}
