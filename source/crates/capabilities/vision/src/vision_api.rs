use campfire_math::Distance;
use campfire_script::{
    ApiBuilder, ApiError, ApiHolder, ApiVersion, Checked, Ctx, MemberDecl, PlayerHandle,
    ScriptLasting, ScriptPosition, Status, Unit,
};
use campfire_values::{TagProperty, Team};

use crate::reveals::RevealArea;
use crate::sight::Sight;
use crate::vision_column::VisionColumn;
use crate::vision_data::VisionData;
use crate::vision_effect::VisionEffect;
use crate::watch::Watch;

/// The script API and data of `vision` beside the queries the view answers: the sight range, the
/// reveal, and the hidden and detects tag properties.
#[derive(Debug)]
pub struct VisionApi;

impl VisionApi {
    pub(crate) fn register(api: &mut ApiBuilder<'_>) {
        Self::register_queries(api);
        let reveal = MemberDecl::call(
            "reveal",
            &[
                &["position", "radius", "ms"],
                &["position", "radius", "ms", "team"],
            ],
            "shows `team`'s vision group, else the acting unit's, the cells within `radius` of `position` for `ms`, from this tick's Vision stage; no hidden unit",
        );
        api.call(
            reveal,
            |ctx: &mut Ctx, position: ScriptPosition, radius: Distance, ms: ScriptLasting| {
                let view = ctx.view();
                let acting = ctx.acting().and_then(|id| view.row(id));
                let team = acting.ok_or_else(|| ApiError::NoActingUnit.fail())?.team;
                Self::reveal(ctx, team, position, radius, ms)
            },
        )
        .call(
            reveal,
            |ctx: &mut Ctx,
             position: ScriptPosition,
             radius: Distance,
             ms: ScriptLasting,
             team: Team| { Self::reveal(ctx, team, position, radius, ms) },
        )
        .call(
            MemberDecl::call(
                "set_sight",
                &[&["unit", "range"]],
                "gives `unit` a sight of `range` in meters in place of its type's, which its stats scale as they scale its type's, from this tick's Vision stage",
            ),
            |ctx: &mut Ctx, unit: Unit, range: Distance| {
                let sight = Sight::new(range.get()).expect("a distance is no negative sight");
                ctx.queue(VisionEffect::OwnSight {
                    unit: unit.id,
                    sight,
                })
            },
        )
        .call(
            MemberDecl::call(
                "set_watch",
                &[&["unit", "range"]],
                "gives `unit` a watch of `range` in meters in place of its type's, the range its guard's and its retaliation's ranges scale, which its stats scale as they scale its type's, from this tick's Vision stage",
            ),
            |ctx: &mut Ctx, unit: Unit, range: Distance| {
                let watch = Watch::new(range.get()).expect("a distance is no negative watch");
                ctx.queue(VisionEffect::OwnWatch {
                    unit: unit.id,
                    watch,
                })
            },
        )
        .tag_property(TagProperty::Hidden, Status::Runs(ApiVersion::FIRST))
        .tag_property(TagProperty::Detects, Status::Runs(ApiVersion::FIRST))
        .data::<VisionData>(&[]);
        Self::register_areas(api);
    }

    /// The calls that take a team and an area, a disc or the whole play area.
    fn register_areas(api: &mut ApiBuilder<'_>) {
        let overloads: &'static [&'static [&'static str]] =
            &[&["team"], &["position", "radius", "team"]];
        let hold = MemberDecl::call(
            "hold_reveal",
            overloads,
            "shows `team` alone, not those that share its vision, the cells within `radius` of `position`, else every cell of the play area, from this tick's Vision stage until `end_reveal` of the same ends it; no hidden unit",
        );
        let end = MemberDecl::call(
            "end_reveal",
            overloads,
            "ends the first reveal `hold_reveal` made of the same team, place and radius; nothing when none holds",
        );
        let explore = MemberDecl::call(
            "explore",
            overloads,
            "marks the cells within `radius` of `position`, else every cell of the play area, explored by `team`'s players, on a map that starts shrouded",
        );
        let shroud = MemberDecl::call(
            "shroud",
            overloads,
            "marks the cells within `radius` of `position`, else every cell of the play area, explored by none of `team`'s players, but those it sees, on a map that starts shrouded",
        );
        Self::on_areas(api, &hold, |team, area| VisionEffect::Reveal {
            team,
            area,
            ticks: None,
        });
        Self::on_areas(api, &end, |team, area| VisionEffect::EndReveal {
            team,
            area,
        });
        Self::on_areas(api, &explore, |team, area| VisionEffect::Explored {
            team,
            area,
            known: true,
        });
        Self::on_areas(api, &shroud, |team, area| VisionEffect::Explored {
            team,
            area,
            known: false,
        });
    }

    /// Binds both calls of `decl`, which each queue what `effect` makes of their team and area.
    fn on_areas(
        api: &mut ApiBuilder<'_>,
        decl: &MemberDecl,
        effect: fn(Team, RevealArea) -> VisionEffect,
    ) {
        api.call(*decl, move |ctx: &mut Ctx, team: Team| {
            ctx.queue(effect(team, RevealArea::All))
        })
        .call(
            *decl,
            move |ctx: &mut Ctx, position: ScriptPosition, radius: Distance, team: Team| {
                ctx.queue(effect(team, Self::disc(position, radius)))
            },
        );
    }

    /// The cells within `radius` of `position`.
    const fn disc(position: ScriptPosition, radius: Distance) -> RevealArea {
        RevealArea::Disc {
            position: position.get(),
            radius: radius.get(),
        }
    }

    /// Queues a reveal to `team` of the cells within `radius` of `position`, for `ms`.
    fn reveal(
        ctx: &Ctx,
        team: Team,
        position: ScriptPosition,
        radius: Distance,
        ms: ScriptLasting,
    ) -> Checked<()> {
        ctx.queue(VisionEffect::Reveal {
            team,
            area: Self::disc(position, radius),
            ticks: Some(ms.get()),
        })
    }

    /// What a unit and a player see, and how far a unit does.
    fn register_queries(api: &mut ApiBuilder<'_>) {
        let can_see = MemberDecl::method(
            ApiHolder::of::<Unit>(),
            "can_see",
            &[&["unit"]],
            "whether its team sees the other unit",
        );
        api.method(can_see, |unit: Unit, other: Unit| {
            VisionColumn::can_see(&unit, &other)
        })
        .method(
            MemberDecl::method(
                ApiHolder::of::<PlayerHandle>(),
                "can_see",
                &[&["unit"]],
                "whether its team sees the unit",
            ),
            |ctx: &Ctx, player: PlayerHandle, unit: Unit| {
                let team = {
                    let names = ctx.view().names();
                    names
                        .teams()
                        .and_then(|teams| teams.of(player.player_slot()))
                };
                VisionColumn::sees(team.expect("a player of the session has a team"), &unit)
            },
        )
        .bind(
            MemberDecl::field(
                ApiHolder::of::<Unit>(),
                "sight_range",
                "how far it sees, in meters on the ground plane, its stats applied, 0 for a unit \
                 of no sight",
            ),
            |unit: &mut Unit| VisionColumn::sight_range(unit),
        );
    }
}
