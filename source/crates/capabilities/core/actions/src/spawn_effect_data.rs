use std::num::{NonZeroU16, NonZeroUsize};

use campfire_common::{DeclaredName, Ticks};
use campfire_declarations::{BookError, Listed, UnitTypeData};
use campfire_geometry::Metric;
use campfire_math::{Distance, Num, Rounding, SinCos, Vec3};
use campfire_names::Filter;
use campfire_script::{ApiBuilder, CallError, Frame, ScriptCall, View};
use campfire_script::{ApiVersion, Status};
use campfire_sim::{Capability, MatchRate};
use campfire_units::{CollisionData, SpawnAt, Stick, Stuck, Tether, Tethered};
use campfire_values::{
    Allegiance, FilterData, Named, Number, RelationSet, Team, TrackId, TypeScope, UnitType,
};
use serde::Deserialize;

use crate::action_target::ActionTarget;
use crate::actions_effect::{ActionsEffect, Inherits, SpawnEnd};
use crate::amount::Amount;
use crate::listed_effect::EffectResolveCx;
use crate::listed_effect::EffectRuleCx;
use crate::listed_effect::effect_data::EffectData;
use crate::listed_effect::error::{EffectError, EffectRule};
use crate::listed_effect::listed_spec::EffectTo;
use crate::listed_effect::listed_spec::{ListedAt, ListedSpec};
use crate::listed_effect::{ListedEffect, ListedEffects};
use crate::spawn_scatter::SpawnScatter;

/// `spawn = { unit_type, count, scatter, team, duration_ms, duration_ms_max, dies, stick, tethered,
/// border, clear, inherits, inside, open_within, turned }`: `count` units, one by default, each
/// scattered under `scatter` (04-capabilities/actions.md, A spawn may count and scatter); a unit of
/// the type `unit_type` of the action's package, of no box body but in its acting unit's stead
/// (04-capabilities/actions.md, A spawn in its maker's stead may stand as a box), where the effect
/// applies, or at the point the list reached, on the mode's team `team` with no player when that is
/// given, and despawning `duration_ms` after it spawns when that is given, or a draw from it to
/// `duration_ms_max`, or dying then under `dies` (04-capabilities/actions.md, A spawn may name its
/// team; 04-capabilities/actions.md, A spawn's life may be drawn; 04-capabilities/actions.md, A
/// timed charge is a spawn's life). Under `stick` it stands on the unit the effect applies to, a
/// rider that leaves as that unit dies or a trap that dies with it and goes off as a unit not
/// friendly to it acts on it (04-capabilities/actions.md, A charge is a unit stuck to its target;
/// 04-capabilities/actions.md, A booby trap goes off as its building is used); under `tethered` it
/// is tied to the acting unit, which it leaves or is orphaned by as that unit dies or leaves, as
/// the tie names, and that unit's `end_tethered` ends it (04-capabilities/actions.md, A remote
/// charge waits for its maker; 04-capabilities/actions.md, A tie names its end). Under `border` it
/// spawns its units in rings about the body of the unit it applies to, and under `clear` none where
/// a unit stands that it must stay clear of (04-capabilities/actions.md, A minefield is a border of
/// spawns). Under `inherits` it spawns at the acting unit's level on that track at least
/// (04-capabilities/actions.md, A spawn may take its maker's level). Under `inside` it rides in a
/// new container (04-capabilities/interaction.md, A parachute is a flying container). Under
/// `open_within` each unit of a type that walks stands at the open cell nearest its place within
/// that many meters of it (04-capabilities/actions.md, A spawn may stand on open ground). Under
/// `turned` it faces as the acting unit does as the effect applies, a dead unit too, as
/// `RebuildHoleExposeDie` turns its hole as its building stood (04-capabilities/actions.md, A spawn
/// may face as its maker).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpawnEffectData {
    pub unit_type: DeclaredName,
    #[serde(default)]
    pub count: Option<NonZeroU16>,
    #[serde(default)]
    pub scatter: Option<SpawnScatter>,
    pub team: Option<DeclaredName>,
    pub duration_ms: Option<Number>,
    pub duration_ms_max: Option<Number>,
    #[serde(default)]
    pub dies: bool,
    #[serde(default)]
    pub stick: Option<Stick>,
    #[serde(default)]
    pub tethered: Option<Tether>,
    #[serde(default)]
    pub border: Option<SpawnBorder>,
    #[serde(default)]
    pub clear: Option<SpawnClearData>,
    #[serde(default)]
    pub inherits: Option<DeclaredName>,
    #[serde(default)]
    pub inside: Option<SpawnInsideData>,
    #[serde(default)]
    pub open_within: Option<Num>,
    #[serde(default)]
    pub turned: bool,
}

/// `inside = { unit_type, to_reached }`: the spawn's unit rides inside a new unit of the container
/// type `unit_type` of the action's package, which spawns in its place, and walks to the place the
/// list reached under `to_reached`, as Zero Hour's `DeliverPayloadNugget` puts each item in a new
/// `PutInContainer` object and `ParachuteDirectly` aims its parachute at the target
/// (04-capabilities/interaction.md, A parachute is a flying container).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpawnInsideData {
    pub unit_type: DeclaredName,
    #[serde(default)]
    pub to_reached: bool,
}

/// A spawn's container, its type resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SpawnInside {
    unit_type: UnitType,
    to_reached: bool,
}

/// `border = { spacing, reach, centered }`: rings of units about a body, `spacing` apart, the first
/// touching the body's bound and each next `spacing` further out while it lies within `reach` of
/// the body's center, the first ring however far, each of as many units as its round holds
/// `spacing` apart, the first at the angle 0, as `GenerateMinefieldBehavior` lays its smart border,
/// on the ground under the place it rings on a planar map, as `placeMinesAroundCircle` lays each
/// mine at the ground's height; under `centered`, a unit at the center first, and the rings about
/// it as a body of half the spacing in place of the place's own, as a smart border not
/// `SmartBorderSkipInterior` lays a mine at its target and rings the mine
/// (04-capabilities/actions.md, A minefield may ring a point); at most `SpawnBorder::MOST` units,
/// the inner rings first, and none from a ring whose radius, count or point passes what a `Num`
/// holds, which no map reaches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpawnBorder {
    pub spacing: Num,
    pub reach: Num,
    #[serde(default)]
    pub centered: bool,
}

/// `clear = { radius, of }`: a spawn makes no unit where a living target that `of` selects
/// relative to its team has a body within `radius` of its place, as `placeMineAt` skips a mine
/// mostly under a structure.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpawnClearData {
    pub radius: Num,
    pub of: FilterData,
}

/// A spawn's clearance, its filter resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SpawnClear {
    radius: Distance,
    of: Filter,
}

/// A listed spawn, its type and team resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SpawnEffectSpec {
    unit_type: UnitType,
    count: NonZeroU16,
    scatter: Option<SpawnScatter>,
    team: Option<Team>,
    life: Option<SpawnLife>,
    stick: Option<Stick>,
    tethered: Option<Tether>,
    border: Option<SpawnBorder>,
    clear: Option<SpawnClear>,
    inherits: Option<TrackId>,
    inside: Option<SpawnInside>,
    open: Option<Distance>,
    turned: bool,
}

/// A spawn's life: its least, the most a draw reaches, and whether its end is a death.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SpawnLife {
    least: Amount,
    most: Option<Amount>,
    dies: bool,
}

impl SpawnLife {
    /// The end of a spawn's life in `frame` at `rate`: after its ticks, a death or a leave.
    fn end(self, frame: &mut Frame, rate: MatchRate) -> SpawnEnd {
        let ticks = self.ticks(frame, rate);
        if self.dies {
            SpawnEnd::Dies(ticks)
        } else {
            SpawnEnd::Leaves(ticks)
        }
    }

    /// Its ticks in `frame` at `rate`: its least, or a draw of whole ticks from it to its most.
    fn ticks(self, frame: &mut Frame, rate: MatchRate) -> Ticks {
        self.least.drawn_duration(self.most, frame, rate)
    }
}

impl SpawnBorder {
    /// The most units a border spawns, a bound no border of a body a map holds and a spacing a
    /// unit's body takes reaches.
    pub const MOST: usize = 1024;

    /// Visits each point of the border about a body of `bound` at `center`, or about its center
    /// unit when it is `centered`, ring by ring from the innermost, each from the angle 0
    /// counter-clockwise seen from above, at most `MOST`, and none from a ring whose radius, count
    /// or point passes what a `Num` holds.
    fn visit(self, center: Vec3, bound: Num, mut visit: impl FnMut(Vec3)) {
        debug_assert!(
            self.spacing > Num::ZERO,
            "the rule refuses a spacing of 0 or less"
        );
        let half = self
            .spacing
            .checked_div_int(2, Rounding::NearestEven)
            .expect("half a spacing fits");
        let mut left = Self::MOST;
        let bound = if self.centered {
            visit(center);
            left -= 1;
            half
        } else {
            bound
        };
        let mut radius = bound.checked_add(half);
        while let Some(ring) = radius {
            let Some(round) = Num::TAU.checked_mul_div(ring, self.spacing, Rounding::Ceiling)
            else {
                return;
            };
            let count = round.ceil().max(1);
            for at in 0..count {
                if left == 0 {
                    return;
                }
                left -= 1;
                let angle = Num::int(360)
                    .checked_mul_div_int(at, count, Rounding::NearestEven)
                    .expect("an angle below 360 fits");
                let offset = Vec3::new(ring, Num::ZERO, Num::ZERO);
                let Some(point) = center.checked_add(offset.rotated_y(SinCos::of_degrees(angle)))
                else {
                    return;
                };
                visit(point);
            }
            radius = ring
                .checked_add(self.spacing)
                .filter(|&next| next < self.reach);
        }
    }
}

impl Listed for SpawnEffectData {
    type Set = ListedEffects;

    const KEY: &'static str = "spawn";

    const STATUS: Status = Status::Runs(ApiVersion::FIRST);

    fn api(_: &mut ApiBuilder<'_>) {}
}

impl SpawnEffectData {
    /// Whether it spawns one unit in the stead of the unit it applies to, `to`: one unit at the
    /// acting unit's place and facing, on no unit and in no container, as a replace spawns.
    fn in_stead(&self, to: EffectTo) -> bool {
        to == EffectTo::Source
            && self.turned
            && self.count.is_none_or(|count| count.get() == 1)
            && self.scatter.is_none()
            && self.border.is_none()
            && self.stick.is_none()
            && self.inside.is_none()
    }
}

impl ListedEffect for SpawnEffectData {
    // A spawn inside a container needs the containers.
    fn needs(&self) -> Option<Capability> {
        self.inside.as_ref().map(|_| Capability::Interaction)
    }

    fn numbers(&self) -> Vec<&Number> {
        self.durations()
    }

    fn durations(&self) -> Vec<&Number> {
        self.duration_ms
            .iter()
            .chain(&self.duration_ms_max)
            .collect()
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

    // A stuck spawn stands on a unit.
    fn takes_point(&self) -> bool {
        self.stick.is_none()
    }

    fn rule(&self, cx: &dyn EffectRuleCx) -> Result<(), BookError> {
        let spawned = cx.package_type(&self.unit_type);
        let Some(spawned) = spawned.filter(|unit| !unit.delivers()) else {
            return Err(cx.unknown(UnitType::NAMES, &self.unit_type));
        };
        let collision = spawned.section::<CollisionData>();
        if collision.is_some_and(|collision| collision.shape.is_box()) && !self.in_stead(cx.to()) {
            return Err(cx.fail(EffectRule::SpawnBox));
        }
        if self.duration_ms.is_none() && self.duration_ms_max.is_some() {
            return Err(cx.fail(EffectRule::MaxAlone));
        }
        if self.duration_ms.is_none() && self.dies {
            return Err(cx.fail(EffectRule::SpawnDiesAlone));
        }
        if let Some(border) = self.border {
            if self.stick.is_some() {
                return Err(cx.fail(EffectRule::SpawnBorderStuck));
            }
            if border.spacing <= Num::ZERO {
                return Err(cx.fail(EffectRule::SpawnSpacing));
            }
        }
        let counted = self.count.is_some_and(|count| count.get() > 1) || self.scatter.is_some();
        if counted && (self.stick.is_some() || self.border.is_some() || self.inside.is_some()) {
            return Err(cx.fail(EffectRule::SpawnCountTied));
        }
        if self
            .count
            .is_some_and(|count| usize::from(count.get()) > SpawnBorder::MOST)
        {
            let most = SpawnBorder::MOST;
            return Err(cx.fail(EffectRule::SpawnCount { most }));
        }
        if self.scatter.is_some_and(|scatter| !scatter.holds()) {
            return Err(cx.fail(EffectRule::SpawnScatter));
        }
        if self
            .clear
            .as_ref()
            .is_some_and(|clear| clear.radius < Num::ZERO)
        {
            return Err(cx.fail(EffectRule::SpawnClearRadius));
        }
        if let Some(within) = self.open_within {
            let tied = self.stick.is_some() || self.inside.is_some();
            if within <= Num::ZERO || tied {
                return Err(cx.fail(EffectRule::SpawnOpen));
            }
        }
        if let Some(inside) = &self.inside {
            let container = cx.package_type(&inside.unit_type);
            if container.is_none_or(UnitTypeData::delivers) {
                return Err(cx.unknown(UnitType::NAMES, &inside.unit_type));
            }
            let tied = self.stick.is_some()
                || self.tethered.is_some()
                || self.border.is_some()
                || self.duration_ms.is_some()
                || self.inherits.is_some();
            if tied {
                return Err(cx.fail(EffectRule::SpawnInsideTied));
            }
        }
        Ok(())
    }

    fn resolve(&self, cx: &mut dyn EffectResolveCx) -> Result<Box<dyn ListedSpec>, EffectError> {
        Ok(Box::new(SpawnEffectSpec {
            unit_type: cx.names().try_named::<UnitType>((
                TypeScope::of_package(cx.names().package()),
                self.unit_type.as_str(),
            ))?,
            count: self.count.unwrap_or(NonZeroU16::MIN),
            scatter: self.scatter,
            team: self
                .team
                .as_ref()
                .map(|team| cx.names().try_named::<Team>(team.as_str()))
                .transpose()?,
            life: match &self.duration_ms {
                Some(least) => Some(SpawnLife {
                    least: cx.amount(least)?,
                    most: cx.amount_if(self.duration_ms_max.as_ref())?,
                    dies: self.dies,
                }),
                None => None,
            },
            stick: self.stick,
            tethered: self.tethered,
            border: self.border,
            clear: match &self.clear {
                Some(clear) => Some(SpawnClear {
                    radius: Distance::new(clear.radius)
                        .expect("the rule refuses a negative radius"),
                    of: cx.names().filter(&clear.of)?,
                }),
                None => None,
            },
            inherits: self
                .inherits
                .as_ref()
                .map(|track| cx.names().try_named::<TrackId>(track.as_str()))
                .transpose()?,
            inside: self
                .inside
                .as_ref()
                .map(|inside| {
                    let unit_type = cx.names().try_named::<UnitType>((
                        TypeScope::of_package(cx.names().package()),
                        inside.unit_type.as_str(),
                    ))?;
                    Ok::<_, EffectError>(SpawnInside {
                        unit_type,
                        to_reached: inside.to_reached,
                    })
                })
                .transpose()?,
            open: self.open_within.map(|within| {
                Distance::new(within).expect("the rule refuses a reach of 0 or less")
            }),
            turned: self.turned,
        }))
    }
}

impl ListedSpec for SpawnEffectSpec {
    /// Queues the unit where the acting unit stands, for a spawn to the source, where its maker
    /// stands, for a spawn to the maker, or at the point or the unit the list reached, or a unit
    /// at each point of its border about that unit's body, on its team with no player, or of the
    /// caster's allegiance as its action began, which a delivery's list keeps once its caster is
    /// gone, stuck to the unit it applies to and tethered to the acting unit when it is so, at
    /// that unit's level on the track it inherits, or inside a new container, which walks to the
    /// place the list reached when it says so, but where its clearance finds a unit, facing as the
    /// acting unit when `turned`. A spawn to the source of a caster gone spawns nothing, as it has no place, as the area of a land
    /// does, and nor does a tethered spawn of a caster gone, which its tie would end at once.
    fn queue(&self, at: ListedAt, frame: &mut Frame, view: &View) -> Result<(), CallError> {
        let tethered = match (self.tethered, frame.running().acting()) {
            (None, _) => None,
            (Some(tether), Some(maker)) => Some(Tethered::to(maker, tether)),
            (Some(_), None) => return Ok(()),
        };
        let allegiance = frame
            .running()
            .allegiance()
            .expect("an action's list runs for its caster's allegiance");
        let row = |id| view.row(id).expect("a list reaches a unit the view holds");
        let reached_at = match at.reached {
            ActionTarget::Point(point) => Some(point),
            ActionTarget::Unit(id) => view.row(id).map(|reached| reached.position),
            ActionTarget::None => None,
        };
        let (position, bound) = match (at.to, at.reached) {
            (EffectTo::Source, _) => {
                let Some(source) = frame.running().acting().and_then(|id| view.row(id)) else {
                    return Ok(());
                };
                (source.position, source.shape.bound())
            }
            (EffectTo::Maker, _) => {
                let maker = row(at.unit());
                (maker.position, maker.shape.bound())
            }
            (EffectTo::Reached, ActionTarget::Point(point)) => (point, Num::ZERO),
            (EffectTo::Reached, ActionTarget::Unit(id)) => {
                let reached = row(id);
                (reached.position, reached.shape.bound())
            }
            (EffectTo::Reached, ActionTarget::None) => {
                unreachable!("the load lets a spawn reach no place only from the source")
            }
        };
        let side = self
            .team
            .map_or(allegiance, |team| Allegiance { team, owner: None });
        let stuck = self.stick.map(|stick| Stuck::to(at.unit(), stick));
        let inherits = match (self.inherits, frame.running().acting()) {
            (Some(track), Some(maker)) => Some(Inherits { track, maker }),
            _ => None,
        };
        let spawn = |position: Vec3, frame: &mut Frame| {
            if self
                .clear
                .is_some_and(|clear| view.reaches_any(side.team, position, clear.radius, &clear.of))
            {
                return;
            }
            let spawn = SpawnAt {
                id: frame.take_id(),
                unit_type: self.unit_type,
                side,
                position,
                angle: Num::ZERO,
                variation: None,
            };
            if let Some(inside) = self.inside {
                let container = SpawnAt {
                    id: frame.take_id(),
                    unit_type: inside.unit_type,
                    ..spawn
                };
                let to = inside.to_reached.then_some(reached_at).flatten();
                frame.queue(ActionsEffect::SpawnInside {
                    at: spawn,
                    container,
                    to,
                });
                return;
            }
            let life = self.life.map(|life| life.end(frame, view.rate()));
            frame.queue(ActionsEffect::Spawn {
                at: spawn,
                life,
                stuck,
                tethered,
                inherits,
                open: self.open,
                faces: self.turned.then(|| frame.running().acting()).flatten(),
            });
        };
        match (self.border, self.scatter) {
            (Some(border), _) => {
                let center = match view.metric() {
                    Metric::Planar => position.ground(),
                    Metric::Spatial => position,
                };
                border.visit(center, bound, |point| spawn(point, frame));
            }
            (None, None) => {
                for _ in 0..self.count.get() {
                    spawn(position, frame);
                }
            }
            (None, Some(scatter)) => {
                let all = Filter::of_relations(RelationSet::All, view.names().tags());
                let gap = Distance::new(scatter.gap).expect("the rule holds a gap above 0");
                let metric = view.metric();
                let mut placed = Vec::with_capacity(NonZeroUsize::from(self.count).get());
                for _ in 0..self.count.get() {
                    let free = |point: Vec3| {
                        let near = |other: &Vec3| {
                            Vec3::ZERO.within(metric.offset(*other, point), scatter.gap)
                        };
                        !placed.iter().any(near) && !view.reaches_any(side.team, point, gap, &all)
                    };
                    let draws = frame
                        .extension_mut::<ScriptCall>()
                        .expect("every match with lists draws");
                    let point = scatter.place(position, |len| draws.pick(len), free);
                    placed.push(point);
                    spawn(point, frame);
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_border_lays_its_rings_from_the_angle_0_and_stops_at_its_most() {
        // About a body of bound 1 at (5, 0, 5), 2 apart, out to 3: one ring of radius 1 + 1 = 2,
        // ⌈2π · 2 / 2⌉ = 7 points, the first at (7, 0, 5); the next ring, of radius 4, lies past
        // the reach. A reach of 0 still lays the first ring.
        let points = |border: SpawnBorder, bound| {
            let mut points = Vec::new();
            border.visit(Vec3::from((5, 0, 5)), bound, |point| points.push(point));
            points
        };
        let border = SpawnBorder {
            spacing: Num::int(2),
            reach: Num::int(3),
            centered: false,
        };
        let laid = points(border, Num::ONE);
        assert_eq!(laid.len(), 7);
        assert_eq!(laid[0], Vec3::from((7, 0, 5)));
        // Centered, whatever the body: one at (5, 0, 5), then the same ring about it as a body of
        // half the spacing, 1, so the body's bound changes nothing.
        let centered = SpawnBorder {
            centered: true,
            ..border
        };
        let ringed = points(centered, Num::int(9));
        assert_eq!(ringed[0], Vec3::from((5, 0, 5)));
        assert_eq!(ringed[1..], laid[..]);
        assert_eq!(points(centered, Num::ZERO), ringed);
        let reach_0 = SpawnBorder {
            reach: Num::ZERO,
            ..border
        };
        assert_eq!(points(reach_0, Num::ONE), laid);
        // A spacing of 2⁻²⁴ out to 1 would lay millions: the border stops at its most.
        let dense = SpawnBorder {
            spacing: Num::EPSILON,
            reach: Num::ONE,
            centered: false,
        };
        assert_eq!(points(dense, Num::ZERO).len(), SpawnBorder::MOST);
        let dense_centered = SpawnBorder {
            centered: true,
            ..dense
        };
        assert_eq!(points(dense_centered, Num::ZERO).len(), SpawnBorder::MOST);
        // A ring past what a `Num` holds lays none: of a radius past it, and of a count of
        // 2π · 2³⁸ ÷ 2⁻²⁴ points.
        let far = SpawnBorder {
            spacing: Num::int(2),
            reach: Num::MAX,
            centered: false,
        };
        assert_eq!(points(far, Num::MAX).len(), 0);
        let huge = Num::MAX.checked_div_int(2, Rounding::Floor).unwrap();
        assert_eq!(points(dense, huge).len(), 0);
        let edge = |border: SpawnBorder, bound| {
            let mut points = Vec::new();
            border.visit(Vec3::new(huge, Num::ZERO, Num::ZERO), bound, |point| {
                points.push(point);
            });
            points
        };
        // A ring of radius 2³⁸ + 2³⁷ about a center at 2³⁸ holds ⌈2π · 1.5⌉ = 10 points, the
        // first past the largest coordinate.
        let wide = SpawnBorder {
            spacing: huge,
            reach: Num::MAX,
            centered: false,
        };
        assert_eq!(edge(wide, huge).len(), 0);
        assert_eq!(points(wide, huge).len(), 10);
    }
}
