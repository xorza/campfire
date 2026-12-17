use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::query::Has;
use bevy_ecs::system::Res;
use bevy_ecs::world::World;
use campfire_common::Tick;
use campfire_declarations::ById;
use campfire_math::{Num, Vec3};
use campfire_sim::{SimComponent, TimedKept, TimedProcess, TimedRuns};
use campfire_states::{Replication, SentPredicted};
use campfire_units::{Dead, Facing, TurnStep, UnitEntity};
use campfire_values::UnitType;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::turret::{Sweep, Turret};

/// Where a unit's turret points: its angle against its body's facing, in degrees from `x`
/// towards `−z`, as a facing turns, taken modulo 360, and its pitch, in degrees above the level,
/// from −90 to 90 (04-capabilities/combat.md, A unit type may have a turret;
/// 04-capabilities/combat.md, A turret may pitch); and its sweep: the side of its target's bearing
/// it swings to next, and the tick before which a shot lets it sweep, if one does
/// (04-capabilities/combat.md, A turret may sweep as it fires). Combat writes it in place each
/// tick; its owner's client predicts it.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurretAim {
    angle: Facing,
    pitch: Num,
    side: SweepSide,
    swept_until: Option<Tick>,
}

/// The side of its target's bearing a sweeping turret swings to: toward a greater angle, or a
/// lesser.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum SweepSide {
    #[default]
    Greater,
    Lesser,
}

impl TurretAim {
    /// `angle` degrees against the body, taken modulo 360, and `pitch` degrees above the level,
    /// sweeping to the greater side next and not sweeping.
    pub const fn of(angle: Num, pitch: Num) -> Self {
        Self {
            angle: Facing::of(angle),
            pitch,
            side: SweepSide::Greater,
            swept_until: None,
        }
    }

    /// The rest of `turret`: along the body, at its pitch's rest, or level for a turret that
    /// does not pitch.
    pub(crate) fn rest(turret: &Turret) -> Self {
        let pitch = turret.pitch.map_or(Num::ZERO, |pitch| pitch.rest);
        Self::of(Num::ZERO, pitch)
    }

    /// Whether it rests as `turret` rests, whichever side it would sweep to next, as a turret
    /// keeps its side as it recenters.
    pub(crate) fn rests(self, turret: &Turret) -> bool {
        Self {
            side: SweepSide::Greater,
            ..self
        } == Self::rest(turret)
    }

    /// It as a shot of a weapon `turret` sweeps leaves in the tick starting at `now`: the aims of
    /// the ticks after it, up to the turret's ticks from it, sweep, as the original's sweeps the
    /// frames after a shot before its `m_enableSweepUntil`.
    #[must_use]
    pub(crate) const fn fired(self, turret: &Turret, now: Tick) -> Self {
        Self {
            swept_until: Some(now.after(turret.swept())),
            ..self
        }
    }

    /// Its angle's degrees, at least 0 and below 360.
    pub const fn angle(self) -> Num {
        self.angle.degrees()
    }

    /// Its pitch's degrees.
    pub const fn pitch(self) -> Num {
        self.pitch
    }

    /// The aim of `turret`, on a unit facing `facing` whose top stands at `top`, at a target
    /// whose place stands at `at`, both points in space: the bearing of `at` on the ground plane
    /// against the facing; and its pitch's fire pitch, or else the pitch of the way from `top` to
    /// `at`, no lower than its least, as `TurretAIAimTurretState::update` aims, level for a
    /// turret that does not pitch. None when the two stand on one point of the ground plane.
    pub(crate) fn toward(turret: &Turret, facing: Facing, top: Vec3, at: Vec3) -> Option<Self> {
        let way = Facing::along([at.x - top.x, at.z - top.z])?;
        let pitch = turret.pitch.map_or(Num::ZERO, |pitch| {
            pitch.fire.unwrap_or_else(|| {
                let ground = top.ground_offset(at).length();
                (at.y - top.y).atan2_degrees(ground).max(pitch.least)
            })
        });
        Some(Self::of(way.degrees() - facing.degrees(), pitch))
    }

    /// It turned toward `aim` by at most `turret`'s turns a tick, its angle the shorter way
    /// round, in the tick starting at `now`. With `sweep`, the sweep of the weapon it aims, its
    /// angle turns instead, while a shot lets it sweep, toward its side of `aim`'s angle by the
    /// sweep's angle, at the sweep's turn, and it swings to the other side once it comes within
    /// the turret's tolerance of the angle it turned toward, whether a shot lets it sweep or not,
    /// as `TurretAIAimTurretState::update` sweeps and turns back once aligned within the 0.035
    /// radians it fires within.
    #[must_use]
    pub(crate) fn aimed(self, aim: Self, turret: &Turret, sweep: Option<Sweep>, now: Tick) -> Self {
        let pitch = turret.pitch.map(|pitch| pitch.turn);
        let held = Self {
            swept_until: self.swept_until.filter(|&until| now < until),
            ..self
        };
        let Some(sweep) = sweep else {
            return held.turned(aim, turret.turn, pitch);
        };
        let (aim, step) = if held.swept_until.is_some() {
            let deg = match held.side {
                SweepSide::Greater => sweep.deg,
                SweepSide::Lesser => -sweep.deg,
            };
            let swung = Self {
                angle: Facing::of(aim.angle() + deg),
                ..aim
            };
            (swung, sweep.turn)
        } else {
            (aim, turret.turn)
        };
        let turned = held.turned(aim, step, pitch);
        if turned.angle.apart(aim.angle) > turret.tolerance {
            return turned;
        }
        let side = match turned.side {
            SweepSide::Greater => SweepSide::Lesser,
            SweepSide::Lesser => SweepSide::Greater,
        };
        Self { side, ..turned }
    }

    /// Whether its angle lies within `sweep`'s angle of `aim`'s, short of it, and its pitch
    /// within `turret`'s tolerance of `aim`'s, as `TurretAIAimTurretState::update` lets a
    /// sweeping weapon fire within its sweep.
    pub(crate) const fn within_sweep(self, aim: Self, sweep: Sweep, turret: &Turret) -> bool {
        let pitch = (self.pitch.to_bits() - aim.pitch.to_bits()).unsigned_abs();
        self.angle.apart(aim.angle).to_bits() < sweep.deg.to_bits()
            && pitch <= turret.tolerance.to_bits().unsigned_abs()
    }

    /// It turned back toward `turret`'s rest by at most half its turns a tick, in the tick
    /// starting at `now`.
    #[must_use]
    pub(crate) fn rested(self, turret: &Turret, now: Tick) -> Self {
        let pitch = turret.pitch.map(|pitch| pitch.back);
        let held = Self {
            swept_until: self.swept_until.filter(|&until| now < until),
            ..self
        };
        let rest = Self {
            side: held.side,
            swept_until: held.swept_until,
            ..Self::rest(turret)
        };
        held.turned(rest, turret.back, pitch)
    }

    /// Whether its angle and its pitch each lie within `tolerance` degrees of `aim`'s, either
    /// way.
    pub(crate) const fn within(self, aim: Self, tolerance: Num) -> bool {
        let pitch = (self.pitch.to_bits() - aim.pitch.to_bits()).unsigned_abs();
        self.angle.apart(aim.angle).to_bits() <= tolerance.to_bits()
            && pitch <= tolerance.to_bits().unsigned_abs()
    }

    /// It turned toward `aim`, its angle by at most `step`, its pitch by at most `pitch`, and
    /// not at all with none.
    fn turned(self, aim: Self, step: TurnStep, pitch: Option<TurnStep>) -> Self {
        let left = aim.pitch - self.pitch;
        let pitched = pitch.map_or(Num::ZERO, |pitch| left.clamp(-pitch.get(), pitch.get()));
        Self {
            angle: self.angle.toward(aim.angle, Some(step)).facing,
            pitch: self.pitch + pitched,
            ..self
        }
    }
}

/// A turret not at its rest is due at once, and stays held until it rests, as the aim turns it
/// each tick, toward its target or back.
impl TimedProcess for TurretAim {
    const RUNS: TimedRuns = TimedRuns::EveryRole;
    const KEPT: TimedKept = TimedKept::BySetters;
    type Parts = (&'static Self, &'static UnitType, Has<Dead>);
    type Books = Res<'static, ById<UnitType, Turret>>;

    /// A turret off its rest turns each tick, but a dead unit's, which holds still until it
    /// lives again.
    fn due(
        turrets: &Res<'_, ById<UnitType, Turret>>,
        (aim, unit_type, dead): (&Self, &UnitType, bool),
    ) -> Option<Tick> {
        let turret = turrets.get(*unit_type)?;
        (!dead && !aim.rests(turret)).then_some(Tick::ZERO)
    }
}

impl SimComponent for TurretAim {
    const NAME: &'static str = "combat.turret_aim";
    type Host = UnitEntity;

    // Its facing's own check holds its angle within a turn, its pitch lies from −90 to 90
    // degrees, and only a unit of a type with a turret has one.
    fn check(&self, world: &World, entity: Entity) -> bool {
        let turrets = world.resource::<ById<UnitType, Turret>>();
        let turreted = world
            .get::<UnitType>(entity)
            .is_some_and(|&unit_type| turrets.get(unit_type).is_some());
        let level = Num::int(-90)..=Num::int(90);
        turreted && self.angle.check(world, entity) && level.contains(&self.pitch)
    }
}

impl Replication for TurretAim {
    const KIND: DataKind = DataKind::Unit;
    type Sending = SentPredicted;
}

#[cfg(test)]
mod tests {
    use crate::turret::turret_aim::{SweepSide, TurretAim};

    impl TurretAim {
        /// The side it sweeps to next.
        pub(crate) const fn side(self) -> SweepSide {
            self.side
        }
    }
}
