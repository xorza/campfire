use std::sync::Arc;

use campfire_actions::{
    EffectData, EffectError, EffectResolveCx, EffectRuleCx, ListedAt, ListedEffect, ListedEffects,
    ListedSpec,
};
use campfire_common::{DeclaredName, PlayerSlot};
use campfire_declarations::{BookError, Listed};
use campfire_script::{ApiBuilder, ApiVersion, CallError, Ctx, Frame, MemberDecl, Status, View};
use campfire_sim::Capability;
use campfire_values::{Number, PerkId};
use serde::Deserialize;

use crate::progression_effect::ProgressionEffect;

/// `perk = "<name>"`: the mode's perk `name` to the player of the unit it applies to, with no
/// point and no requirement, as `ctx.grant_perk` gives it; a unit of no player takes none
/// (04-capabilities/progression.md, A perk is an effect).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(transparent)]
pub struct PerkEffectData(pub DeclaredName);

/// A listed perk, its name resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PerkEffectSpec {
    perk: PerkId,
}

impl Listed for PerkEffectData {
    type Set = ListedEffects;

    const KEY: &'static str = "perk";

    const STATUS: Status = Status::Runs(ApiVersion::FIRST);

    fn into_listed(self) -> Arc<dyn ListedEffect> {
        Arc::new(self)
    }

    fn api(api: &mut ApiBuilder<'_>) {
        api.call(
            MemberDecl::mode_call(
                "grant_perk",
                &[&["player", "id"]],
                "gives `player` the perk `id`, with no point and no requirement, and its modifier",
            ),
            |ctx: &mut Ctx, player: PlayerSlot, perk: PerkId| {
                ctx.queue(ProgressionEffect::GrantPerk { player, perk })
            },
        );
    }
}

impl ListedEffect for PerkEffectData {
    fn needs(&self) -> Option<Capability> {
        Some(Capability::Progression)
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

    fn resolve(&self, cx: &mut dyn EffectResolveCx) -> Result<Arc<dyn ListedSpec>, EffectError> {
        Ok(Arc::new(PerkEffectSpec {
            perk: cx.names().named::<PerkId>(self.0.as_str())?,
        }))
    }
}

impl ListedSpec for PerkEffectSpec {
    fn queue(&self, at: ListedAt, frame: &mut Frame, view: &View) -> Result<(), CallError> {
        let Some(player) = view.row(at.unit()).and_then(|row| row.owner) else {
            return Ok(());
        };
        frame.queue(ProgressionEffect::GrantPerk {
            player,
            perk: self.perk,
        });
        Ok(())
    }
}
