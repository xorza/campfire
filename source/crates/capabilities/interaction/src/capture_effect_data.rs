use campfire_actions::{
    EffectData, EffectError, EffectResolveCx, EffectRuleCx, ListedAt, ListedEffect, ListedEffects,
    ListedSpec,
};
use campfire_common::{DeclaredName, PlayerSlot};
use campfire_declarations::{BookError, Listed};
use campfire_script::{
    ApiBuilder, ApiVersion, CallError, CapabilityRefusal, Checked, Ctx, Frame, MemberDecl, Status,
    Unit, View,
};
use campfire_sim::{Capability, StableId};
use campfire_values::{Allegiance, Number, Team};
use serde::Deserialize;

use crate::error::InteractionRefusal;
use crate::interaction_effect::InteractionEffect;

/// `capture = { team }`: gives the unit it applies to the side its list acts for, its caster's
/// owner and team as its action began, or the mode's team `team` with no player when that is
/// given; nothing to a unit of that side already, or to a container of `capture`, which takes its
/// riders' side (04-capabilities/interaction.md, A capture is an effect).
/// `ctx.capture(unit, by)` gives `unit` the side of `by`, `ctx.capture(id, player)` the unit of
/// `id`, in the world or inside a container, the side of `player`, `ctx.capture(id, player, team)`
/// that player and the team `team`, and `ctx.capture(id, team)` the team `team` with no player.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaptureEffectData {
    pub team: Option<DeclaredName>,
}

/// A listed capture, its team resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct CaptureEffectSpec {
    team: Option<Team>,
}

impl Listed for CaptureEffectData {
    type Set = ListedEffects;

    const KEY: &'static str = "capture";

    const STATUS: Status = Status::Runs(ApiVersion::FIRST);

    fn api(api: &mut ApiBuilder<'_>) {
        let capture = MemberDecl::call(
            "capture",
            &[
                &["unit", "by"],
                &["id", "player"],
                &["id", "player", "team"],
                &["id", "team"],
            ],
            "gives `unit` the side of the unit `by`, its player and team, or the unit of the \
             stable id `id`, one inside a container too, that of `player`, of its own team or of \
             `team`, or of `team` alone with no player; nothing to a unit of that side, a \
             container that takes its riders' side, or an id of no unit",
        );
        api.call(capture, |ctx: &mut Ctx, unit: Unit, by: Unit| {
            let side = by.read(|row| Allegiance {
                team: row.team,
                owner: row.owner,
            })?;
            ctx.queue(InteractionEffect::Capture {
                unit: unit.id,
                side,
            })
        })
        .call(capture, |ctx: &mut Ctx, id: i64, player: PlayerSlot| {
            let names = ctx.view().names();
            let teams = names.teams().expect("a match of players has teams");
            let team = teams.of(player).expect("a player plays on a team");
            let owner = Some(player);
            Self::give(ctx, id, Allegiance { team, owner })
        })
        .call(
            capture,
            |ctx: &mut Ctx, id: i64, player: PlayerSlot, team: Team| {
                if !ctx.view().names().fields(player, team) {
                    return Err(InteractionRefusal::PlayerOffTeam.fail().into());
                }
                let owner = Some(player);
                Self::give(ctx, id, Allegiance { team, owner })
            },
        )
        .call(capture, |ctx: &mut Ctx, id: i64, team: Team| {
            Self::give(ctx, id, Allegiance { team, owner: None })
        });
    }
}

impl CaptureEffectData {
    /// Queues the capture of the unit of `id` by `side`; nothing for an id of none.
    fn give(ctx: &Ctx, id: i64, side: Allegiance) -> Checked<()> {
        let Some(unit) = StableId::from_int(id) else {
            return Ok(());
        };
        ctx.queue(InteractionEffect::Capture { unit, side })
    }
}

impl ListedEffect for CaptureEffectData {
    fn needs(&self) -> Option<Capability> {
        Some(Capability::Interaction)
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

    fn resolve(&self, cx: &mut dyn EffectResolveCx) -> Result<Box<dyn ListedSpec>, EffectError> {
        let team = self.team.as_ref();
        let team = team.map(|team| cx.names().try_named::<Team>(team.as_str()));
        Ok(Box::new(CaptureEffectSpec {
            team: team.transpose()?,
        }))
    }
}

impl ListedSpec for CaptureEffectSpec {
    fn queue(&self, at: ListedAt, frame: &mut Frame, _: &View) -> Result<(), CallError> {
        let side = match self.team {
            Some(team) => Allegiance { team, owner: None },
            None => frame
                .running()
                .allegiance()
                .expect("an action's list runs for its caster's allegiance"),
        };
        frame.queue(InteractionEffect::Capture {
            unit: at.unit(),
            side,
        });
        Ok(())
    }
}
