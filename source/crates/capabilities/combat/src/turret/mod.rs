use std::num::NonZeroI64;

use campfire_actions::{ActionSlots, SlotKind, SlotKindBook, TurretMount};
use campfire_common::Ticks;
use campfire_declarations::{BookCx, BookError, ById, ByIdBuilder, PerId};
use campfire_math::{Num, Rounding, SinCos, Vec3};
use campfire_sim::MatchRate;
use campfire_units::TurnStep;
use campfire_values::UnitType;

use crate::barrels::Barrel;
use crate::turret::turret_aim::TurretAim;
use crate::turret::turret_data::{TurretData, TurretPitchData, TurretSweepData};

pub(crate) mod aiming;
pub(crate) mod turret_aim;
pub(crate) mod turret_data;

/// A unit type's turret as a match runs it (04-capabilities/combat.md, A unit type may have a
/// turret): how far it turns a tick toward its target, and back toward its rest at half that,
/// how near its target's bearing and pitch it lets an attack start, the kind of slot whose
/// attacks it carries and its places among its unit's slots of that kind, by their bits, the
/// point of its unit's frame it turns about, its pitch, if it pitches, and its sweeps, by their
/// places, and the ticks a shot lets them sweep.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Turret {
    pub(crate) turn: TurnStep,
    pub(crate) back: TurnStep,
    pub(crate) tolerance: Num,
    pub(crate) slot: SlotKind,
    pub(crate) places: u64,
    pub(crate) pivot: Vec3,
    pub(crate) pitch: Option<Pitching>,
    sweeps: Box<[Sweep]>,
    swept: Ticks,
}

/// A turret's sweep as a match runs it (04-capabilities/combat.md, A turret may sweep as it
/// fires): the place among its unit's slots of the turret's kind of the weapon it sweeps, how far
/// either side of its target's bearing it swings, in degrees, and how far it turns a tick as it
/// swings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Sweep {
    place: u8,
    pub(crate) deg: Num,
    pub(crate) turn: TurnStep,
}

/// A turret's pitch as a match runs it (04-capabilities/combat.md, A turret may pitch): how far
/// it pitches a tick toward its aim, and back toward its rest at half that, the pitch it fires
/// at, if one, the least it aims at a target, its rest, each in degrees above the level, and the
/// point of its unit's frame it pitches about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Pitching {
    pub(crate) turn: TurnStep,
    pub(crate) back: TurnStep,
    pub(crate) fire: Option<Num>,
    pub(crate) least: Num,
    pub(crate) rest: Num,
    pub(crate) pivot: Vec3,
}

impl Turret {
    /// The places among its unit's slots of its kind a turret may carry, as their bits.
    pub const MOST_PLACES: u8 = 64;

    /// How long a shot of a weapon it sweeps lets it sweep, as `TurretAI::updateTurretAI` enables
    /// a sweep for 3 frames of the original's 30 a second after each shot.
    const SWEPT_MS: u64 = 100;

    /// The turret of `data`, its attacks those of the slot kind `slot` at its places, its turns a
    /// tick at `rate`, each rounded once and at least a bit, so a turret always turns.
    pub fn of(data: &TurretData, slot: SlotKind, rate: MatchRate) -> Self {
        let [turn, back] = Self::steps(data.turn_rate, rate);
        let places = data.places.as_ref().map_or(u64::MAX, |places| {
            places.iter().fold(0, |bits, &place| bits | (1 << place))
        });
        Self {
            turn,
            back,
            tolerance: data.tolerance_deg,
            slot,
            places,
            pivot: data.pivot.get(),
            pitch: data.pitch.map(|pitch| Pitching::of(&pitch, rate)),
            sweeps: data
                .sweeps
                .iter()
                .map(|sweep| Sweep::of(sweep, data.turn_rate, rate))
                .collect(),
            swept: rate.duration(Self::SWEPT_MS).expect("a sweep's time fits"),
        }
    }

    /// The turns a tick of `turn_rate` degrees a second at `rate`, toward an aim and back at
    /// half of it, each rounded once and at least a bit.
    fn steps(turn_rate: Num, rate: MatchRate) -> [TurnStep; 2] {
        let hz = NonZeroI64::from(rate.hz()).get();
        [1, 2].map(|divisor| {
            let step = turn_rate
                .checked_div_int(hz * divisor, Rounding::NearestEven)
                .expect("a turn rate over a tick rate fits");
            TurnStep::new(step.max(Num::EPSILON)).expect("a turn rate is positive")
        })
    }
}

impl Turret {
    /// Whether it carries the attacks of the slot `slot` of `slots`: one of its kind, at one of
    /// its places among the slots of that kind, as Zero Hour's turret aims the weapon slots its
    /// `ControlledWeaponSlots` names (`AIUpdateInterface::getWhichTurretForWeaponSlot`).
    pub(crate) fn carries(&self, slots: &ActionSlots, slot: u8) -> bool {
        self.place(slots, slot)
            .is_some_and(|place| (self.places >> place) & 1 == 1)
    }

    /// Its sweep of the weapon in the slot `slot` of `slots`, when it carries the slot and
    /// sweeps the weapon of its place.
    pub(crate) fn sweep(&self, slots: &ActionSlots, slot: u8) -> Option<Sweep> {
        let place = self
            .place(slots, slot)
            .filter(|&place| (self.places >> place) & 1 == 1)?;
        let at = self
            .sweeps
            .binary_search_by_key(&place, |sweep| sweep.place);
        at.ok().map(|at| self.sweeps[at])
    }

    /// The ticks a shot of a weapon it sweeps lets it sweep.
    pub(crate) const fn swept(&self) -> Ticks {
        self.swept
    }

    /// The place among the slots of its kind in `slots` of the slot `slot`, when the slot is of
    /// its kind and its place one a turret may carry.
    fn place(&self, slots: &ActionSlots, slot: u8) -> Option<u8> {
        let held = slots.slot(slot)?;
        let before = slots.iter().take(usize::from(slot));
        let place = before.filter(|other| other.kind == held.kind).count();
        let place = u8::try_from(place).ok()?;
        (held.kind == self.slot && place < Self::MOST_PLACES).then_some(place)
    }

    /// `barrel` as the turret at `aim` carries it in its unit's frame: pitched by the aim's pitch
    /// about the level axis across the unit through its pitch's pivot, then turned by the aim's
    /// angle about the vertical through its pivot, as `Weapon::calcProjectileLaunchPosition`
    /// moves a launch bone (04-capabilities/combat.md, A shot leaves its weapon's barrel).
    pub(crate) fn carried(&self, aim: TurretAim, barrel: Barrel) -> Barrel {
        let Barrel { mut at, mut way } = barrel;
        if let Some(pitch) = self.pitch {
            let raise = SinCos::of_degrees(aim.pitch());
            at = (at - pitch.pivot).rotated_z(raise) + pitch.pivot;
            way = way.rotated_z(raise);
        }
        let turn = SinCos::of_degrees(aim.angle());
        Barrel {
            at: (at - self.pivot).rotated_y(turn) + self.pivot,
            way: way.rotated_y(turn),
        }
    }
}

impl Sweep {
    /// The sweep of `data` on a turret of `turn_rate` degrees a second, its turn a tick at
    /// `rate` its speed times the turret's, rounded once and at least a bit.
    fn of(data: &TurretSweepData, turn_rate: Num, rate: MatchRate) -> Self {
        let hz = NonZeroI64::from(rate.hz()).get();
        let step = turn_rate
            .checked_mul_div(data.speed, Num::int(hz), Rounding::NearestEven)
            .expect("a sweep's turn over a tick rate fits");
        Self {
            place: data.place,
            deg: data.deg,
            turn: TurnStep::new(step.max(Num::EPSILON)).expect("a sweep's turn is positive"),
        }
    }
}

impl Pitching {
    fn of(data: &TurretPitchData, rate: MatchRate) -> Self {
        let [turn, back] = Turret::steps(data.turn_rate, rate);
        Self {
            turn,
            back,
            fire: data.fire_deg,
            least: data.least_deg,
            rest: data.rest_deg,
            pivot: data.pivot.get(),
        }
    }
}

impl PerId<UnitType> for Turret {
    const SCRIPTS_ONLY: bool = false;
}

impl Turret {
    /// The turret of each unit type that stands with one, its attacks those of its slot kind; an
    /// error for a kind the mode does not declare.
    pub fn book(cx: &BookCx<'_>) -> Result<ById<UnitType, Self>, BookError> {
        let kinds = cx.book::<SlotKindBook>()?.kinds();
        let mut book = ByIdBuilder::default();
        for unit in cx.standing() {
            let Some(turret) = unit.data.section::<TurretData>() else {
                continue;
            };
            let slot = kinds
                .names()
                .try_named(turret.slot.as_str())
                .map_err(|name| unit.at().unknown(name))?;
            book.set(unit.unit_type, Self::of(turret, slot, cx.rate()));
        }
        Ok(book.build())
    }

    /// The mount of each unit type that stands with a turret.
    pub fn mounts(cx: &BookCx<'_>) -> Result<ById<UnitType, TurretMount>, BookError> {
        let mut book = ByIdBuilder::default();
        for unit in cx.standing() {
            if unit.data.section::<TurretData>().is_some() {
                book.set(unit.unit_type, TurretMount);
            }
        }
        Ok(book.build())
    }
}

#[cfg(test)]
mod tests;
