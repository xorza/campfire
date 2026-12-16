use std::num::NonZeroI64;

use campfire_common::Ticks;
use campfire_declarations::{BookCx, BookError, ById, ByIdBuilder, PerId};
use campfire_geometry::Radius;
use campfire_math::{Num, Rounding, SinCos};
use campfire_names::{Filter, Filters, TagNames};
use campfire_sim::MatchRate;
use campfire_units::UnitTypes;
use campfire_values::{UnitType, UnknownName};

use crate::free_fall_data::{FallDrag, FreeFallData};
use crate::projectile_data::{
    CruiseData, ProjectileData, ProjectileFlightData, ProjectileHits, SteerTurn, StraightData,
};
use crate::projectile_flight::ProjectileFlight;

/// A projectile type as a match runs it: its speed a tick, half its width, the radius of the
/// circle it flies as, the units it hits, by no filter when it hits nothing, and how it flies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectileSpec {
    pub(crate) speed: Num,
    pub(crate) half_width: Radius,
    pub(crate) hits: Filters,
    pub(crate) flight: FlightSpec,
}

/// How a projectile type flies, each way with what only it takes: homing on a unit or along a
/// line, each straight, on a curve, steered, or falling.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FlightSpec {
    Homing(StraightSpec),
    Line(StraightSpec),
    Curve(CurveSpec),
    Steered(SteerSpec),
    Fall(FallSpec),
}

/// What a straight flight, homing or along a line, takes: its range if it has its own, whether it
/// stops at its first hit, and whether it hits a unit once a cast.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct StraightSpec {
    pub(crate) range: Option<Num>,
    pub(crate) stop_on_hit: bool,
    pub(crate) once_per_cast: bool,
}

/// A steer as a match runs it (04-capabilities/actions.md, A projectile may be steered): its launch
/// speed a tick, its ignition in ticks, rounded up, the speed it gains each tick, its turn a tick
/// as the sine and the cosine of its angle, none for a turn of half a turn or more, which turns it
/// any way, its straight run, its lock at a unit and at a point and its cruise in meters, its fuel
/// in ticks, rounded up, none for no fuel, half the gravity it falls by in meters a tick squared,
/// and whether it tracks its target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SteerSpec {
    pub(crate) launch: Num,
    pub(crate) ignition: Ticks,
    pub(crate) acceleration: Num,
    pub(crate) turn: SteerTurnSpec,
    pub(crate) straight: Num,
    pub(crate) lock: Num,
    pub(crate) point_lock: Num,
    pub(crate) fuel: Option<Ticks>,
    pub(crate) fall: Option<Num>,
    pub(crate) cruise: Option<CruiseData>,
    pub(crate) tracks: bool,
}

/// A steer's turn as a match runs it: the most its heading turns a tick, all the way round for
/// 180° or more, or its thrust.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SteerTurnSpec {
    Rate(Option<SinCos>),
    Thrust(ThrustSpec),
}

/// A thrust as a match runs it (04-capabilities/actions.md, A missile thrusts): the most it thrusts
/// from its heading, all the way round for 180°, the share of its velocity its thrust damps a tick,
/// its acceleration over its speed, at most 1, its gravity a tick squared, and its least speed a
/// tick within its lock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ThrustSpec {
    pub(crate) angle: Option<SinCos>,
    pub(crate) damping: Num,
    pub(crate) gravity: Num,
    pub(crate) lock_speed: Num,
}

/// A fall as a match runs it (04-capabilities/actions.md, A dropped bomb falls from rest): how it
/// drops, its end height, and the units over whose tops it ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FallSpec {
    pub(crate) drop: FallDrop,
    pub(crate) end_height: Num,
    pub(crate) over: Option<Filter>,
}

/// How a fall drops: slowed by the air, keeping a share of its speed each tick,
/// `1 − gravity ÷ (speed × rate)`, 0 for a gravity that reaches its speed within a tick, `lag`
/// meters behind a fall at its speed from the start, `speed² ÷ gravity`, 0 when it keeps none; or
/// by its gravity alone, in meters a tick squared. Each is rounded once from its data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FallDrop {
    Air { keep: Num, lag: Num },
    Free { gravity: Num },
}

impl FallSpec {
    /// The fall of `data` by a type of `speed` m/s at `rate`, over the units it selects among the
    /// tags of `tags`; an error for a filter of a tag `tags` lacks.
    fn of(
        data: &FreeFallData,
        speed: Num,
        rate: MatchRate,
        tags: &TagNames,
    ) -> Result<Self, UnknownName> {
        let hz = NonZeroI64::from(rate.hz()).get();
        let drop = match data.drag {
            FallDrag::Air => {
                let loses = data
                    .gravity
                    .checked_div(
                        speed
                            .checked_mul_int(hz)
                            .expect("a speed times a tick rate fits"),
                        Rounding::NearestEven,
                    )
                    .expect("a fall's gravity over a speed a tick fits");
                if loses < Num::ONE {
                    let lag = speed
                        .checked_mul_div(speed, data.gravity, Rounding::NearestEven)
                        .expect("a speed squared over a gravity from 2⁻²⁴ fits");
                    FallDrop::Air {
                        keep: Num::ONE - loses,
                        lag,
                    }
                } else {
                    FallDrop::Air {
                        keep: Num::ZERO,
                        lag: Num::ZERO,
                    }
                }
            }
            FallDrag::None => FallDrop::Free {
                gravity: data
                    .gravity
                    .checked_div_int(hz * hz, Rounding::NearestEven)
                    .expect("a gravity over a tick rate squared fits"),
            },
        };
        let over = data.over.as_ref().map(|over| Filter::resolve(over, tags));
        Ok(Self {
            drop,
            end_height: data.end_height,
            over: over.transpose()?,
        })
    }

    /// How far it fell `ticks` ticks from rest at `speed` a tick; none past what a number holds.
    /// Slowed by the air, it is Zero Hour's step of a velocity that keeps its share each tick and
    /// gains its gravity, summed: `speed × ticks − lag × keep × (1 − keep^ticks)`, rounded once
    /// from the exact product of its power; by its gravity alone, the same step of a share of 1,
    /// `gravity × ticks × (ticks + 1) ÷ 2`.
    pub(crate) fn drop(self, speed: Num, ticks: u32) -> Option<Num> {
        match self.drop {
            FallDrop::Air { keep, lag } => {
                let left = Num::ONE - keep.fraction_pow(ticks);
                let lag = lag.checked_mul_mul(keep, left, Rounding::NearestEven)?;
                speed.checked_mul_int(i64::from(ticks))?.checked_sub(lag)
            }
            FallDrop::Free { gravity } => {
                let ticks = i64::from(ticks);
                gravity.checked_mul_int(ticks * (ticks + 1) / 2)
            }
        }
    }
}

/// A curve as a match runs it: its inner points, `[fraction, height]` each, how far its end
/// follows its target a tick, and its life in ticks, rounded up, if it has one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CurveSpec {
    pub(crate) first: [Num; 2],
    pub(crate) second: [Num; 2],
    pub(crate) follow: Num,
    pub(crate) life: Option<Ticks>,
}

impl ProjectileSpec {
    /// The spec of `data`: its speed a tick at `rate`, and what it hits among the tags of
    /// `tags`; an error for a filter of a tag `tags` lacks.
    pub fn of(
        data: &ProjectileData,
        tags: &TagNames,
        rate: MatchRate,
    ) -> Result<Self, UnknownName> {
        let hits = match data.hits() {
            ProjectileHits::Nothing => Filters::default(),
            ProjectileHits::Units(filters) => Filters::resolve(filters.as_slice(), tags)?,
        };
        let per_tick = |speed: Num| {
            speed
                .checked_div_int(NonZeroI64::from(rate.hz()).get(), Rounding::NearestEven)
                .expect("a speed over a tick rate fits")
        };
        let hz = NonZeroI64::from(rate.hz()).get();
        let straight = |straight: StraightData| StraightSpec {
            range: straight.range,
            stop_on_hit: straight.stop_on_hit,
            once_per_cast: straight.once_per_cast,
        };
        let speed = data.speed();
        let flight = match data.flight() {
            ProjectileFlightData::Homing(homing) => FlightSpec::Homing(straight(*homing)),
            ProjectileFlightData::Line(line) => FlightSpec::Line(straight(*line)),
            ProjectileFlightData::Curve(curve) => FlightSpec::Curve(CurveSpec {
                first: curve.first,
                second: curve.second,
                follow: per_tick(curve.follow),
                life: curve.life_ms.map(|ms| {
                    rate.duration(ms.into())
                        .expect("a life of 32 bits of milliseconds counts in ticks")
                }),
            }),
            ProjectileFlightData::Steered(steer) => {
                let turn = match steer.turn {
                    SteerTurn::Rate(rate) => {
                        let degrees = rate
                            .checked_div_int(hz, Rounding::NearestEven)
                            .expect("a turn rate over a tick rate fits");
                        SteerTurnSpec::Rate(
                            (degrees < Num::int(180)).then(|| SinCos::of_degrees(degrees)),
                        )
                    }
                    SteerTurn::Thrust(thrust) => SteerTurnSpec::Thrust(ThrustSpec {
                        angle: (thrust.angle_deg < Num::int(180))
                            .then(|| SinCos::of_degrees(thrust.angle_deg)),
                        // A tick's acceleration over a tick's speed, `a / hz² / (s / hz)`, is
                        // `a / (s · hz)`, rounded once; a speed whose product overflows damps
                        // less than a bit, and a quotient that overflows is past 1.
                        damping: speed.checked_mul_int(hz).map_or(Num::ZERO, |over| {
                            steer
                                .acceleration
                                .checked_div(over, Rounding::NearestEven)
                                .map_or(Num::ONE, |damping| damping.min(Num::ONE))
                        }),
                        gravity: thrust
                            .gravity
                            .checked_div_int(hz * hz, Rounding::NearestEven)
                            .expect("a gravity over a tick rate squared fits"),
                        lock_speed: per_tick(thrust.lock_speed),
                    }),
                };
                FlightSpec::Steered(SteerSpec {
                    launch: per_tick(steer.launch_speed.unwrap_or(speed)),
                    ignition: rate
                        .ticks(steer.ignition_ms.into())
                        .expect("an ignition of 32 bits of milliseconds counts in ticks"),
                    acceleration: steer
                        .acceleration
                        .checked_div_int(hz * hz, Rounding::NearestEven)
                        .expect("an acceleration over a tick rate squared fits"),
                    turn,
                    straight: steer.straight,
                    lock: steer.lock,
                    point_lock: steer.point_lock.unwrap_or(steer.lock),
                    fuel: steer.fuel_ms.map(|fuel| {
                        rate.duration(fuel.into())
                            .expect("a fuel of 32 bits of milliseconds counts in ticks")
                    }),
                    fall: steer.fall_gravity.map(|gravity| {
                        gravity
                            .checked_div_int(2 * hz * hz, Rounding::NearestEven)
                            .expect("a gravity over a tick rate squared fits")
                    }),
                    cruise: steer.cruise,
                    tracks: steer.tracks,
                })
            }
            ProjectileFlightData::Fall(fall) => {
                FlightSpec::Fall(FallSpec::of(fall, speed, rate, tags)?)
            }
        };
        Ok(Self {
            speed: per_tick(speed),
            half_width: Radius::new(data.width() / 2)
                .expect("a projectile's data holds a width a radius holds twice"),
            hits,
            flight,
        })
    }

    /// Its speed a tick as it launches: a steered type's launch speed, 0 for a fall, which
    /// launches at rest, any other's speed.
    pub const fn launch_speed(&self) -> Num {
        match self.flight {
            FlightSpec::Steered(steer) => steer.launch,
            FlightSpec::Fall(_) => Num::ZERO,
            FlightSpec::Homing(_) | FlightSpec::Line(_) | FlightSpec::Curve(_) => self.speed,
        }
    }

    /// How it flies.
    pub const fn flight(&self) -> ProjectileFlight {
        match self.flight {
            FlightSpec::Homing(_) => ProjectileFlight::Homing,
            FlightSpec::Line(_) => ProjectileFlight::Line,
            FlightSpec::Curve(_) => ProjectileFlight::Curve,
            FlightSpec::Steered(_) => ProjectileFlight::Steered,
            FlightSpec::Fall(_) => ProjectileFlight::Fall,
        }
    }

    /// What its straight flight takes, homing or along a line; none for a curve or a steer.
    pub(crate) const fn straight(&self) -> Option<StraightSpec> {
        match self.flight {
            FlightSpec::Homing(straight) | FlightSpec::Line(straight) => Some(straight),
            FlightSpec::Curve(_) | FlightSpec::Steered(_) | FlightSpec::Fall(_) => None,
        }
    }

    /// Whether it homes on a unit.
    pub const fn homes(&self) -> bool {
        matches!(self.flight, FlightSpec::Homing(_))
    }

    /// Its own range of a straight flight; none for one of its action's range, a curve or a
    /// steer.
    pub(crate) const fn own_range(&self) -> Option<Num> {
        match self.straight() {
            Some(straight) => straight.range,
            None => None,
        }
    }

    /// Its curve, when it flies one.
    pub(crate) const fn curve(&self) -> Option<CurveSpec> {
        match self.flight {
            FlightSpec::Curve(curve) => Some(curve),
            _ => None,
        }
    }

    /// Its steer, when it is steered.
    pub(crate) const fn steer(&self) -> Option<SteerSpec> {
        match self.flight {
            FlightSpec::Steered(steer) => Some(steer),
            _ => None,
        }
    }

    /// Its fall, when it falls.
    pub(crate) const fn fall(&self) -> Option<FallSpec> {
        match self.flight {
            FlightSpec::Fall(fall) => Some(fall),
            _ => None,
        }
    }
}

impl PerId<UnitType> for ProjectileSpec {
    const SCRIPTS_ONLY: bool = false;
}

impl ProjectileSpec {
    /// The spec of each projectile type, its filters resolved against the match's tags; an error
    /// for a tag the match does not have.
    pub fn book(cx: &BookCx<'_>) -> Result<ById<UnitType, Self>, BookError> {
        let tags = cx.fact::<UnitTypes>()?.tags();
        let mut book = ByIdBuilder::default();
        for unit in cx.types() {
            let Some(projectile) = unit.data.section::<ProjectileData>() else {
                continue;
            };
            let spec =
                Self::of(projectile, tags, cx.rate()).map_err(|name| unit.at().unknown(name))?;
            book.set(unit.unit_type, spec);
        }
        Ok(book.build())
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU32;

    use campfire_codec::Toml;

    use super::*;

    #[test]
    fn a_projectile_launches_at_its_steers_launch_speed_or_else_at_its_speed() {
        // At 30 ticks a second, a missile of 30 m/s flies 1 m a tick: its steer of a launch speed
        // of 15 m/s leaves at ½ m a tick, one of none at the missile's speed, as a homing shell.
        let rate = MatchRate::new(NonZeroU32::new(30).unwrap());
        let launch = |text: &str| {
            let data = Toml::parse::<ProjectileData>(text).unwrap();
            let spec = ProjectileSpec::of(&data, &TagNames::default(), rate).unwrap();
            spec.launch_speed()
        };
        let steer = "turn_rate = 90, fuel_ms = 1000";
        assert_eq!(
            launch(&format!(
                "speed = 30\nsteer = {{ launch_speed = 15, {steer} }}"
            )),
            Num::HALF
        );
        assert_eq!(
            launch(&format!("speed = 30\nsteer = {{ {steer} }}")),
            Num::ONE
        );
        assert_eq!(launch("speed = 30\nhoming = true"), Num::ONE);
        assert_eq!(launch("speed = 30\nfall = { gravity = 450 }"), Num::ZERO);
    }

    #[test]
    fn a_fall_tends_to_its_speed_as_zero_hours_step_does_summed_in_closed_form() {
        // At 30 ticks a second, a fall of 30 m/s, 1 m a tick, by 450 m/s², ½ m a tick squared,
        // keeps 1 − 450 ÷ 900 = ½ of its speed each tick and lags 30² ÷ 450 = 2 m: its speed
        // goes ½, ¾, ⅞ a tick, as Zero Hour's `v ← v · ½ + ½` does, so it falls ½, 1¼, 2⅛ and
        // 3 1⁄16 m, k − 1 + 2⁻ᵏ, in k ticks. A gravity of 900 m/s² or more reaches the speed in
        // a tick, so it keeps none and falls 1 m a tick. Zero Hour's bomb, of a friction of 1 a
        // second, falls by 64 m/s² toward 64 m/s: it keeps 29⁄30, rounded once, 16 217 975 bits,
        // and lags 64 m, so in 3 s, 90 ticks of 35 791 394 bits, it falls 90 × 35 791 394 bits −
        // 64 × 16 217 975 × (2²⁴ − 793 644) bits ÷ 2⁴⁸, 133.059929 m, within 7 µm of the
        // 133.059935 m of the original's steps, `v ← v · 29⁄30 + 64⁄900` summed. With no drag,
        // a fall by 900 m/s², 1 m a tick squared, steps `v ← v + 1` whatever its speed, so it
        // falls 1, 3, 6 and 10 m, k (k + 1) ÷ 2, in k ticks.
        let rate = MatchRate::new(NonZeroU32::new(30).unwrap());
        let tags = TagNames::default();
        let fall_of = |speed: i64, gravity: i64, drag| {
            let data = FreeFallData::new(Num::int(gravity), Num::ZERO).unwrap();
            (
                FallSpec::of(&data.drag(drag), Num::int(speed), rate, &tags).unwrap(),
                Num::int(speed) / 30,
            )
        };
        let fall = |speed, gravity| fall_of(speed, gravity, FallDrag::Air);
        let air = |keep, lag| FallDrop::Air { keep, lag };
        let (half, tick) = fall(30, 450);
        assert_eq!(half.drop, air(Num::HALF, Num::int(2)));
        let drops = [0, 1, 2, 3, 4, 24].map(|ticks| half.drop(tick, ticks).unwrap());
        let quarter = Num::QUARTER;
        let want = [
            Num::ZERO,
            Num::HALF,
            Num::ONE + quarter,
            Num::int(2) + quarter / 2,
            Num::int(3) + quarter / 4,
            Num::int(23) + Num::EPSILON,
        ];
        assert_eq!(drops, want);
        for gravity in [900, 1800] {
            let (at_once, tick) = fall(30, gravity);
            assert_eq!(at_once.drop, air(Num::ZERO, Num::ZERO));
            assert_eq!(at_once.drop(tick, 7), Some(Num::int(7)));
        }
        let (bomb, tick) = fall(64, 64);
        assert_eq!(bomb.drop, air(Num::from_bits(16_217_975), Num::int(64)));
        let dropped = bomb.drop(tick, 90).unwrap();
        assert_eq!(dropped.to_bits(), 2_232_375_167);
        let (free, tick) = fall_of(30, 900, FallDrag::None);
        assert_eq!(free.drop, FallDrop::Free { gravity: Num::ONE });
        let drops = [0, 1, 2, 3, 4].map(|ticks| free.drop(tick, ticks).unwrap());
        assert_eq!(drops, [0, 1, 3, 6, 10].map(Num::int));
    }
}
