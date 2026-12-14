use campfire_actions::{
    Amount, EffectData, EffectError, EffectResolveCx, EffectRuleCx, ListedAt, ListedEffect,
    ListedEffects, ListedSpec,
};
use campfire_common::{DeclaredName, PlayerSlot};
use campfire_declarations::{BookError, Listed};
use campfire_math::Num;
use campfire_script::{
    ApiBuilder, CallError, CapabilityRefusal, Ctx, Frame, MemberDecl, Unit, View,
};
use campfire_script::{ApiVersion, Status};
use campfire_sim::Capability;
use campfire_values::{Number, TrackId};
use serde::de::Error;
use serde::{Deserialize, Deserializer};

use crate::progression_api::ProgressionApi;
use crate::progression_effect::ProgressionEffect;

/// `xp = { track, amount }`: experience on a track the unit has; or `xp = { track, levels }`,
/// the experience its type needs for that many levels more on the track, none past its last
/// (04-capabilities/progression.md, A level is an effect).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XpEffectData {
    pub track: DeclaredName,
    pub gives: XpGives,
}

/// What an `xp` gives: an amount of experience, or levels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum XpGives {
    Amount(Number),
    Levels(Number),
}

/// A listed experience, its track resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct XpEffectSpec {
    track: TrackId,
    gives: XpGivesSpec,
}

/// What a listed experience gives, its params resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum XpGivesSpec {
    Amount(Amount),
    Levels(Amount),
}

/// Data is untrusted, so an `xp` of both an `amount` and `levels`, or of neither, fails to read.
impl<'de> Deserialize<'de> for XpEffectData {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Debug, Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Fields {
            track: DeclaredName,
            amount: Option<Number>,
            levels: Option<Number>,
        }
        let fields = Fields::deserialize(deserializer)?;
        let gives = match (fields.amount, fields.levels) {
            (Some(amount), None) => XpGives::Amount(amount),
            (None, Some(levels)) => XpGives::Levels(levels),
            _ => {
                let problem = "an `xp` gives an `amount` or `levels`, one";
                return Err(D::Error::custom(problem));
            }
        };
        Ok(Self {
            track: fields.track,
            gives,
        })
    }
}

impl XpGives {
    const fn number(&self) -> &Number {
        match self {
            Self::Amount(number) | Self::Levels(number) => number,
        }
    }
}

impl Listed for XpEffectData {
    type Set = ListedEffects;

    const KEY: &'static str = "xp";

    const STATUS: Status = Status::Runs(ApiVersion::FIRST);

    fn api(api: &mut ApiBuilder<'_>) {
        let add_xp = MemberDecl::call(
            "add_xp",
            &[&["unit", "track", "amount"]],
            "gives `unit` `amount` of experience on `track`, one of its unit type's",
        );
        api.call(
            add_xp,
            |ctx: &mut Ctx, unit: Unit, track: TrackId, amount: Num| {
                let effect = ProgressionEffect::add_xp(ctx.view(), unit.id, track, amount);
                ctx.queue(effect.map_err(CapabilityRefusal::fail)?)
            },
        );
        let add_levels = MemberDecl::call(
            "add_levels",
            &[&["unit", "track", "levels"]],
            "gives `unit` the experience its type needs for `levels` levels more on `track`, one of its unit type's, none past the track's last",
        );
        api.call(
            add_levels,
            |ctx: &mut Ctx, unit: Unit, track: TrackId, levels: i64| {
                let effect = ProgressionEffect::add_levels(ctx.view(), unit.id, track, levels);
                ctx.queue(effect.map_err(CapabilityRefusal::fail)?)
            },
        );
        let add_player_levels = MemberDecl::mode_call(
            "add_player_levels",
            &[&["player", "track", "levels"]],
            "gives `player` the experience it needs for `levels` levels more on `track`, a player track, none past the track's last, and the points they give",
        );
        api.call(
            add_player_levels,
            |ctx: &mut Ctx, player: PlayerSlot, track: TrackId, levels: i64| {
                let effect = {
                    let frame = ctx.frame();
                    let call = ProgressionApi::call(&frame);
                    ProgressionEffect::add_player_levels(call, player, track, levels)
                };
                ctx.queue(effect.map_err(CapabilityRefusal::fail)?)
            },
        );
    }
}

impl ListedEffect for XpEffectData {
    fn needs(&self) -> Option<Capability> {
        Some(Capability::Progression)
    }

    fn numbers(&self) -> Vec<&Number> {
        vec![self.gives.number()]
    }

    fn durations(&self) -> Vec<&Number> {
        Vec::new()
    }

    fn counts(&self) -> Vec<&Number> {
        match &self.gives {
            XpGives::Amount(_) => Vec::new(),
            XpGives::Levels(levels) => vec![levels],
        }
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
        let gives = match &self.gives {
            XpGives::Amount(amount) => XpGivesSpec::Amount(cx.amount(amount)?),
            XpGives::Levels(levels) => XpGivesSpec::Levels(cx.amount(levels)?),
        };
        Ok(Box::new(XpEffectSpec {
            track: cx.names().try_named::<TrackId>(self.track.as_str())?,
            gives,
        }))
    }
}

impl ListedSpec for XpEffectSpec {
    /// A unit `view` does not hold, or that does not have the track, fails the call, as
    /// `ctx.add_xp` and `ctx.add_levels` do.
    fn queue(&self, at: ListedAt, frame: &mut Frame, view: &View) -> Result<(), CallError> {
        let id = at.unit();
        let effect = match self.gives {
            XpGivesSpec::Amount(amount) => {
                ProgressionEffect::add_xp(view, id, self.track, amount.number(frame))
            }
            XpGivesSpec::Levels(levels) => {
                let levels = levels.number(frame).to_int();
                let levels = levels.expect("the load holds a count whole");
                ProgressionEffect::add_levels(view, id, self.track, levels)
            }
        };
        frame.queue(effect.map_err(|refusal| CallError::Api(refusal.refused()))?);
        Ok(())
    }
}
