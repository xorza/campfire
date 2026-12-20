use campfire_common::PlayerSlot;
use campfire_math::Num;
use campfire_script::{
    ApiBuilder, ApiHolder, CapabilityRefusal, Checked, Ctx, Frame, MemberDecl, PlayerHandle, Unit,
};
use campfire_values::{PerkId, TrackId};
use campfire_visibility::DataKind;

use crate::barred_perk::PerkBar;
use crate::error::ProgressionRefusal;
use crate::perk_data::PerkData;
use crate::progression_call::ProgressionCall;
use crate::progression_column::ProgressionColumn;
use crate::progression_effect::ProgressionEffect;
use crate::tracks::track_data::TrackData;

/// The script API of `progression` beside its effects' calls: `on_level_up`; reads of a unit's
/// progress and points; and reads of a player's perks and points.
#[derive(Debug)]
pub struct ProgressionApi;

impl ProgressionApi {
    pub(crate) fn register(api: &mut ApiBuilder<'_>) {
        let unit =
            |name, description| MemberDecl::field(ApiHolder::of::<Unit>(), name, description);
        let method = |name, signature, description| {
            MemberDecl::method(ApiHolder::of::<Unit>(), name, signature, description)
        };
        api.method(
            method(
                "xp",
                &[&["track"]],
                "its experience on `track`, one of its unit type's",
            ),
            |unit: Unit, track: TrackId| {
                ProgressionColumn::xp(unit.view(), unit.admit(DataKind::Progression)?, track)
            },
        )
        .method(
            method(
                "track_level",
                &[&["track"]],
                "its level on `track`, one of its unit type's",
            ),
            |unit: Unit, track: TrackId| -> Checked<i64> {
                let level = ProgressionColumn::level(
                    unit.view(),
                    unit.admit(DataKind::Progression)?,
                    track,
                )?;
                Ok(i64::from(level.get()))
            },
        )
        .bind(
            unit(
                "points",
                "its unspent points, which a unit with the `level` track has",
            ),
            |unit: &mut Unit| -> Checked<i64> {
                let points =
                    ProgressionColumn::points(unit.view(), unit.admit(DataKind::Progression)?)?;
                Ok(i64::from(points.get()))
            },
        )
        .method(
            MemberDecl::method(
                ApiHolder::of::<PlayerHandle>(),
                "has_perk",
                &[&["id"]],
                "whether it has the perk `id`",
            ),
            |ctx: &Ctx, player: PlayerHandle, perk: PerkId| -> Checked<bool> {
                let player = player.player_slot();
                ctx.view().admit_player(player, DataKind::Progression)?;
                let frame = ctx.frame();
                Ok(Self::call(&frame).has_perk(player, perk))
            },
        )
        .bind(
            MemberDecl::field(
                ApiHolder::of::<PlayerHandle>(),
                "perk_points",
                "its unspent points to learn perks, which a player of a track of points has",
            ),
            |ctx: &Ctx, player: &mut PlayerHandle| -> Checked<i64> {
                let player = player.player_slot();
                ctx.view().admit_player(player, DataKind::Progression)?;
                let frame = ctx.frame();
                let points = Self::call(&frame)
                    .points(player)
                    .ok_or_else(|| ProgressionRefusal::NoPoints.fail())?;
                Ok(i64::from(points))
            },
        )
        .call(
            MemberDecl::mode_call(
                "cap_player_level",
                &[&["player", "track", "level"]],
                "`player` gains on `track`, a player track, no experience past what `level`, from 1, \
                 or the track's last below it, needs, in place of the cap before; what it holds \
                 stays",
            ),
            |ctx: &mut Ctx, player: PlayerSlot, track: TrackId, level: i64| {
                let effect = {
                    let frame = ctx.frame();
                    ProgressionEffect::cap_player_level(Self::call(&frame), player, track, level)
                };
                ctx.queue(effect.map_err(CapabilityRefusal::fail)?)
            },
        )
        .call(
            MemberDecl::mode_call(
                "raise_player_level",
                &[&["player", "track", "level"]],
                "gives `player` the experience it needs to reach `level`, from 1, on `track`, a \
                 player track, or the track's last below it, as `add_player_levels` gives it; \
                 nothing for a player at it or past",
            ),
            |ctx: &mut Ctx, player: PlayerSlot, track: TrackId, level: i64| {
                let effect = {
                    let frame = ctx.frame();
                    ProgressionEffect::raise_player_level(Self::call(&frame), player, track, level)
                };
                ctx.queue(effect.map_err(CapabilityRefusal::fail)?)
            },
        )
        .call(
            MemberDecl::mode_call(
                "scale_player_xp",
                &[&["player", "scale"]],
                "what deaths give `player` on its tracks is scaled by `scale`, not negative, \
                 rounded up, in place of the scale before, 1 as the match starts",
            ),
            |ctx: &mut Ctx, player: PlayerSlot, scale: Num| {
                let effect = ProgressionEffect::scale_player_gains(player, scale);
                ctx.queue(effect.map_err(CapabilityRefusal::fail)?)
            },
        )
        .call(
            MemberDecl::mode_call(
                "learn_perk",
                &[&["player", "id"]],
                "`player` learns the perk `id` for its cost, as its order to learn it would; \
                 nothing when it may not",
            ),
            |ctx: &mut Ctx, player: PlayerSlot, perk: PerkId| {
                ctx.queue(ProgressionEffect::LearnPerk { player, perk })
            },
        )
        .engine_enum::<PerkBar>()
        .call(
            MemberDecl::mode_call(
                "bar_perk",
                &[&["player", "id", "bar"]],
                "`player` may not learn the perk `id`, which its panel shows as the `PerkBar` \
                 `bar` says, until it is allowed",
            ),
            |ctx: &mut Ctx, player: PlayerSlot, perk: PerkId, bar: PerkBar| {
                let bar = Some(bar);
                ctx.queue(ProgressionEffect::BarPerk { player, perk, bar })
            },
        )
        .call(
            MemberDecl::mode_call(
                "allow_perk",
                &[&["player", "id"]],
                "`player` may learn the perk `id` again, for its cost",
            ),
            |ctx: &mut Ctx, player: PlayerSlot, perk: PerkId| {
                let bar = None;
                ctx.queue(ProgressionEffect::BarPerk { player, perk, bar })
            },
        )
        .data::<TrackData>(&[])
        .data::<PerkData>(&[]);
    }

    /// The running call's part of progression, of its frame `frame`.
    pub(crate) fn call(frame: &Frame) -> &ProgressionCall {
        frame
            .extension::<ProgressionCall>()
            .expect("every call holds progression's")
    }
}
