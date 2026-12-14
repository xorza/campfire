use campfire_actions::{
    EffectData, EffectError, EffectResolveCx, EffectRuleCx, ListedAt, ListedEffect, ListedEffects,
    ListedSpec,
};
use campfire_common::DeclaredName;
use campfire_declarations::{BookError, Listed};
use campfire_script::{ApiBuilder, ApiVersion, CallError, CapabilityRefusal, Frame, Status, View};
use campfire_sim::Capability;
use campfire_values::{Number, Share};
use serde::Deserialize;

use crate::error::ModeRefusal;
use crate::mode_call::ModeCall;
use crate::mode_effect::ModeEffect;

/// `bounty_share = { share }`: raises the bounty share of the player of the unit it applies to to
/// `share`, and lowers it never, as `CashBountyPower` sets a bounty only above the one held;
/// nothing for a unit of no player, and a refusal in a mode of no `[bounty]`
/// (04-capabilities/games.md, A bounty is its center's upgrade; 04-capabilities/games.md, A
/// bounty's share is exact). It gives scripts no call, as `ctx.set_bounty_share` sets a share.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BountyShareEffectData {
    pub share: Share,
}

impl Listed for BountyShareEffectData {
    type Set = ListedEffects;

    const KEY: &'static str = "bounty_share";

    const STATUS: Status = Status::Runs(ApiVersion::FIRST);

    fn api(_: &mut ApiBuilder<'_>) {}
}

impl ListedEffect for BountyShareEffectData {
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
        Vec::new()
    }

    fn takes_point(&self) -> bool {
        false
    }

    fn rule(&self, _: &dyn EffectRuleCx) -> Result<(), BookError> {
        Ok(())
    }

    fn resolve(&self, _: &mut dyn EffectResolveCx) -> Result<Box<dyn ListedSpec>, EffectError> {
        Ok(Box::new(*self))
    }
}

impl ListedSpec for BountyShareEffectData {
    fn queue(&self, at: ListedAt, frame: &mut Frame, view: &View) -> Result<(), CallError> {
        let bounty = (frame.extension::<ModeCall>()).is_some_and(|call| call.spec().bounty);
        if !bounty {
            return Err(CallError::Api(ModeRefusal::NoBounty.refused()));
        }
        let Some(player_slot) = view.row(at.unit()).and_then(|row| row.owner) else {
            return Ok(());
        };
        frame.queue(ModeEffect::RaiseBountyShare {
            player_slot,
            share: self.share,
        });
        Ok(())
    }
}
