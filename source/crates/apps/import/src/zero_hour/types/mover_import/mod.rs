use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU32;

use campfire_common::DeclaredName;
use campfire_math::{Num, Vec3};
use campfire_navigation::{LocomotorAppearance, LocomotorData, ZeroHourLocomotor};
use campfire_stats::UpgradeData;
use campfire_values::{EngineStat, Number, Share, Stat};

use crate::zero_hour::error::TypeError;
use crate::zero_hour::format::game_float;
use crate::zero_hour::format::ini::locomotor_ini::{Appearance, Locomotor};
use crate::zero_hour::format::ini::object_ini::ini_object::IniObject;
use crate::zero_hour::modifiers::imported_modifier::ImportedModifier;
use crate::zero_hour::modifiers::mode_modifiers::{ModeModifiers, ModifierClash, ModifierSource};

/// A type's Zero Hour mover, of a locomotor of `TREADS`, `TWO_LEGS`, `FOUR_WHEELS` or `MOTORCYCLE`
/// that drives it on the ground (04-capabilities/navigation.md, Each appearance moves as its
/// mover): its `locomotor`, its acceleration in meters a second squared, and its hurt, of a
/// locomotor whose damaged numbers differ from its own (04-capabilities/stats.md, A hurt type may
/// hold a modifier).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ImportedMover {
    pub(crate) locomotor: ZeroHourLocomotor,
    pub(crate) acceleration: Num,
    pub(crate) hurt: Option<MoverHurt>,
}

/// A mover's hurt: the share of its life at and below which it moves at its locomotor's damaged
/// numbers, the game's `UnitReallyDamagedThreshold`, and what its stats change by: its
/// `SpeedDamaged` less its `Speed`, its `TurnRateDamaged` less its `TurnRate` and its
/// `AccelerationDamaged` less its `Acceleration`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MoverHurt {
    pub(crate) below: Share,
    pub(crate) change: MoverChange,
}

/// What a mover's `move_speed`, `turn_rate` and `acceleration` change by, each the difference of
/// the numbers its stats hold, so the changed stat is the number it changes to exactly.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct MoverChange {
    pub(crate) speed: Num,
    pub(crate) turn_rate: Num,
    pub(crate) acceleration: Num,
}

/// What an upgraded locomotor set changes a mover by: its upgraded locomotor's numbers less its
/// own, and its upgraded hurt's change less its own's, which holds at the hurt's share, each none
/// of no change (09-zero-hour.md, An upgraded locomotor is a modifier).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct UpgradedMover {
    pub(crate) moving: Option<MoverChange>,
    pub(crate) hurt: Option<MoverChange>,
}

/// The names of the modifiers of the hurt movers, one for each change, shared among the types of
/// that change, `really_damaged_<n>` from 1 in the changes' order, each of the amount it adds to
/// each stat it changes, which the mode's modifiers hold.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct MoverImport {
    names: BTreeMap<MoverChange, DeclaredName>,
}

impl ImportedMover {
    /// The mover of `object` that `locomotor` drives, of the game's `really_damaged` threshold;
    /// none for an appearance no mover drives as; an error for a number the engine's mover does
    /// not hold.
    pub(crate) fn of(
        object: &IniObject,
        locomotor: &Locomotor,
        really_damaged: f32,
    ) -> Result<Option<Self>, TypeError> {
        let appearance = match locomotor.appearance {
            Appearance::Treads => LocomotorAppearance::Treads,
            Appearance::Legs => LocomotorAppearance::TwoLegs,
            Appearance::Wheels => LocomotorAppearance::FourWheels,
            Appearance::Motorcycle => LocomotorAppearance::Motorcycle,
            Appearance::Other | Appearance::Thrust | Appearance::Hover | Appearance::Wings => {
                return Ok(None);
            }
        };
        let num = |value: f32| game_float::to_num(value).map_err(|_| TypeError::Locomotor);
        // A number past the world's bound, as the template's `BIGNUM` of a braking or a turning
        // speed it leaves out, is the bound.
        let bounded = |value: f32| num(value).map(|value| value.min(Vec3::BOUND));
        let geometry = object.geometry();
        let mover = ZeroHourLocomotor {
            appearance,
            braking: bounded(locomotor.braking())?,
            min_speed: num(locomotor.min_speed)?,
            min_turn_speed: bounded(locomotor.min_turn_speed())?,
            pivot: num(locomotor.pivot * geometry.bounding_circle())?,
            backwards: locomotor.backwards,
            three_point: num(5.0 * geometry.major)?,
            lateral_friction: num(object.lateral_friction())?,
            close_enough: num(locomotor.close_enough())?,
            corrects: !object.is_dozer(),
        };
        if !mover.holds() {
            return Err(TypeError::Locomotor);
        }
        let change = MoverChange {
            speed: num(locomotor.speed_damaged())? - num(locomotor.speed)?,
            turn_rate: num(locomotor.turn_rate_damaged())? - num(locomotor.turn_rate)?,
            acceleration: num(locomotor.acceleration_damaged())? - num(locomotor.acceleration)?,
        };
        let hurt = if change.changes() {
            let below = game_float::to_share(really_damaged).ok_or(TypeError::Locomotor)?;
            Some(MoverHurt { below, change })
        } else {
            None
        };
        Ok(Some(Self {
            locomotor: mover,
            acceleration: num(locomotor.acceleration)?,
            hurt,
        }))
    }

    /// Its `locomotor` section.
    pub(crate) const fn data(&self) -> LocomotorData {
        LocomotorData::ZeroHour(self.locomotor)
    }

    /// What `upgraded`, the mover of `object` by its upgraded locomotor `by`, changes it by, a
    /// mover of `object` by its own `own`; an error for a number the engine does not hold.
    pub(crate) fn upgraded(
        &self,
        own: &Locomotor,
        upgraded: &Self,
        by: &Locomotor,
    ) -> Result<UpgradedMover, TypeError> {
        let num = |value: f32| game_float::to_num(value).map_err(|_| TypeError::Locomotor);
        let moving = MoverChange {
            speed: num(by.speed)? - num(own.speed)?,
            turn_rate: num(by.turn_rate)? - num(own.turn_rate)?,
            acceleration: upgraded.acceleration - self.acceleration,
        };
        let hurt = upgraded.hurt_change().less(self.hurt_change());
        Ok(UpgradedMover {
            moving: moving.changes().then_some(moving),
            hurt: hurt.changes().then_some(hurt),
        })
    }

    /// What its hurt changes its stats by; no change for a mover of no hurt.
    fn hurt_change(&self) -> MoverChange {
        self.hurt.map_or(MoverChange::NONE, |hurt| hurt.change)
    }
}

impl MoverChange {
    /// No change.
    const NONE: Self = Self {
        speed: Num::ZERO,
        turn_rate: Num::ZERO,
        acceleration: Num::ZERO,
    };

    /// Whether it changes a stat.
    fn changes(self) -> bool {
        self != Self::NONE
    }

    /// It less `other`, stat by stat.
    fn less(self, other: Self) -> Self {
        Self {
            speed: self.speed - other.speed,
            turn_rate: self.turn_rate - other.turn_rate,
            acceleration: self.acceleration - other.acceleration,
        }
    }

    /// The modifier that adds it to each stat it changes.
    pub(crate) fn modifier(self) -> ImportedModifier {
        let stats = [
            (EngineStat::MoveSpeed, self.speed),
            (EngineStat::TurnRate, self.turn_rate),
            (EngineStat::Acceleration, self.acceleration),
        ]
        .into_iter()
        .filter(|&(_, by)| by != Num::ZERO)
        .map(|(stat, by)| (Stat::Engine(stat), Number::from(by)));
        ImportedModifier::adding(stats)
    }
}

impl MoverImport {
    /// The hurts of `movers`, the movers of the import's types, their modifiers given to
    /// `modifiers`; an error for a modifier's name another stage gave.
    pub(crate) fn of<'m>(
        movers: impl IntoIterator<Item = &'m ImportedMover>,
        modifiers: &mut ModeModifiers,
    ) -> Result<Self, ModifierClash> {
        let changes: BTreeSet<MoverChange> = movers
            .into_iter()
            .filter_map(|mover| Some(mover.hurt?.change))
            .collect();
        let mut import = Self::default();
        for (at, change) in (1..).zip(changes) {
            let name = DeclaredName::new(&format!("really_damaged_{at}"))
                .expect("a modifier's name the import gives");
            modifiers.insert(ModifierSource::Hurt, name.clone(), change.modifier())?;
            import.names.insert(change, name);
        }
        Ok(import)
    }

    /// The upgrade entry of the hurt of `mover`, of no trigger, its share and the modifier of its
    /// change; none for a mover of no hurt (04-capabilities/stats.md, A hurt is an upgrade entry).
    pub(crate) fn hurt(&self, mover: &ImportedMover) -> Option<UpgradeData> {
        let hurt = mover.hurt?;
        Some(UpgradeData {
            triggers: Vec::new(),
            all: false,
            sources: NonZeroU32::MIN,
            conflicts: Vec::new(),
            when: None,
            below: Some(hurt.below),
            stays: false,
            modifier: self.names[&hurt.change].clone(),
        })
    }
}

#[cfg(test)]
mod tests;
