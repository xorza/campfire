use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU32;

use campfire_common::DeclaredName;
use campfire_math::{Num, Vec3};
use campfire_navigation::{LocomotorAppearance, LocomotorData, LocomotorSet, ZeroHourLocomotor};
use campfire_stats::UpgradeData;
use campfire_units::DriveSet;
use campfire_values::{EngineStat, FilterTag, Number, Share, Stat, TagFilterData};

use crate::zero_hour::error::TypeError;
use crate::zero_hour::format::game_float;
use crate::zero_hour::format::ini::locomotor_ini::{Appearance, Locomotor};
use crate::zero_hour::format::ini::object_ini::ini_locomotor_set::IniLocomotorSet;
use crate::zero_hour::format::ini::object_ini::ini_object::IniObject;
use crate::zero_hour::modifiers::imported_modifier::ImportedModifier;
use crate::zero_hour::modifiers::mode_modifiers::{ModeModifiers, ModifierClash, ModifierSource};
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;

/// A type's Zero Hour mover, of a locomotor of `TREADS`, `TWO_LEGS`, `FOUR_WHEELS` or `MOTORCYCLE`
/// that drives it on the ground (04-capabilities/navigation.md, Each appearance moves as its
/// mover): its `locomotor`, its acceleration in meters a second squared, its hurt, of a
/// locomotor whose damaged numbers differ from its own (04-capabilities/stats.md, A hurt type may
/// hold a modifier), and what its attack's and its way home's sets change its stats by, none for a
/// set it lacks (04-capabilities/navigation.md, A mover may drive by its sortie's locomotor).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ImportedMover {
    pub(crate) locomotor: ZeroHourLocomotor,
    pub(crate) acceleration: Num,
    pub(crate) hurt: Option<MoverHurt>,
    pub(crate) attack: Option<SetChange>,
    pub(crate) home: Option<SetChange>,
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

/// What another locomotor set changes a mover by: its locomotor's numbers less its own, and its
/// hurt's change less its own's, which holds at the hurt's share, each none of no change
/// (09-zero-hour.md, An upgraded locomotor is a modifier; 04-capabilities/navigation.md, A mover
/// may drive by its sortie's locomotor).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SetChange {
    pub(crate) moving: Option<MoverChange>,
    pub(crate) hurt: Option<MoverHurt>,
}

/// The names of the modifiers of the hurt movers, one for each change, shared among the types of
/// that change, `really_damaged_<n>` from 1 in the changes' order, and of the changes of their
/// attack's and their way home's sets alike, `drive_set_<n>`, each of the amount it adds to each
/// stat it changes, which the mode's modifiers hold.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct MoverImport {
    names: BTreeMap<MoverChange, DeclaredName>,
    drives: BTreeMap<MoverChange, DeclaredName>,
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
            Appearance::Hover => LocomotorAppearance::Hover,
            Appearance::Wings => LocomotorAppearance::Wings,
            Appearance::Other | Appearance::Thrust => {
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
            // A flier is never where it may not be, as `fixInvalidPosition` pushes no locomotor
            // of `AIR` out.
            corrects: !object.is_dozer() && !locomotor.flies(),
            attack: None,
            home: None,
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
            attack: None,
            home: None,
        }))
    }

    /// It with the attack's and the way home's sets of `object`'s `JetAIUpdate`, its own
    /// locomotor `own`, each the first locomotor of its set that drives, of `rules`; none for a set
    /// of `SET_NORMAL` or of no locomotor that drives, as `chooseLocomotorSet` keeps the set it
    /// has; an error for a number the engine does not hold, and for a set's locomotor that differs
    /// from its own past what a set holds.
    pub(crate) fn driven(
        self,
        object: &IniObject,
        own: &Locomotor,
        rules: &ZeroHourRules,
    ) -> Result<Self, TypeError> {
        let Some(jet) = object.fight().jet else {
            return Ok(self);
        };
        let set = |set: IniLocomotorSet| -> Result<Option<(LocomotorSet, SetChange)>, TypeError> {
            let by = (object.locomotor_set(set).iter())
                .filter_map(|name| rules.locomotors.get(name))
                .find(|locomotor| locomotor.drives() || locomotor.flies());
            let Some(by) = by.filter(|_| set != IniLocomotorSet::Normal) else {
                return Ok(None);
            };
            let threshold = rules.game_data.really_damaged_threshold;
            let other = Self::of(object, by, threshold)?.ok_or(TypeError::Locomotor)?;
            let kept = ZeroHourLocomotor {
                braking: self.locomotor.braking,
                min_speed: self.locomotor.min_speed,
                min_turn_speed: self.locomotor.min_turn_speed,
                ..other.locomotor
            };
            if kept != self.locomotor {
                return Err(TypeError::Locomotor);
            }
            Ok(Some((
                other.locomotor.own(),
                self.set_change(own, &other, by)?,
            )))
        };
        let attack = set(jet.attack_set)?;
        let home = set(jet.home_set)?;
        Ok(Self {
            locomotor: ZeroHourLocomotor {
                attack: attack.map(|(set, _)| set),
                home: home.map(|(set, _)| set),
                ..self.locomotor
            },
            attack: attack.map(|(_, change)| change),
            home: home.map(|(_, change)| change),
            ..self
        })
    }

    /// Its `locomotor` section.
    pub(crate) const fn data(&self) -> LocomotorData {
        LocomotorData::ZeroHour(self.locomotor)
    }

    /// What `other`, the mover of its object by another set's locomotor `by`, changes it by, a
    /// mover of its object by its own `own`; an error for a number the engine does not hold.
    pub(crate) fn set_change(
        &self,
        own: &Locomotor,
        other: &Self,
        by: &Locomotor,
    ) -> Result<SetChange, TypeError> {
        let num = |value: f32| game_float::to_num(value).map_err(|_| TypeError::Locomotor);
        let moving = MoverChange {
            speed: num(by.speed)? - num(own.speed)?,
            turn_rate: num(by.turn_rate)? - num(own.turn_rate)?,
            acceleration: other.acceleration - self.acceleration,
        };
        let change = other.hurt_change().less(self.hurt_change());
        // Either hurt is of the game's one threshold.
        let below = other.hurt.or(self.hurt).map(|hurt| hurt.below);
        Ok(SetChange {
            moving: moving.changes().then_some(moving),
            hurt: below
                .filter(|_| change.changes())
                .map(|below| MoverHurt { below, change }),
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
        let movers: Vec<&ImportedMover> = movers.into_iter().collect();
        let hurts = movers.iter().filter_map(|mover| Some(mover.hurt?.change));
        let drives = movers.iter().flat_map(|mover| {
            let sets = [mover.attack, mover.home].into_iter().flatten();
            sets.flat_map(|set| [set.moving, set.hurt.map(|hurt| hurt.change)])
                .flatten()
        });
        let mut import = Self::default();
        let named = [
            (
                ModifierSource::Hurt,
                "really_damaged",
                hurts.collect::<BTreeSet<_>>(),
            ),
            (ModifierSource::DriveSet, "drive_set", drives.collect()),
        ];
        for (source, prefix, changes) in named {
            for (at, change) in (1..).zip(changes) {
                let name = DeclaredName::new(&format!("{prefix}_{at}"))
                    .expect("a modifier's name the import gives");
                modifiers.insert(source, name.clone(), change.modifier())?;
                let names = match source {
                    ModifierSource::Hurt => &mut import.names,
                    _ => &mut import.drives,
                };
                names.insert(change, name);
            }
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

    /// The upgrade entries of the sets of `mover`: of each set it has, the modifier of its change
    /// while its unit holds the set's tag, and that of its hurt's change while it also is hurt, as
    /// the set's locomotor takes its own numbers and its own damaged ones
    /// (04-capabilities/navigation.md, A mover may drive by its sortie's locomotor).
    pub(crate) fn drives(&self, mover: &ImportedMover) -> Vec<UpgradeData> {
        let sets = [
            (DriveSet::ATTACK, mover.attack),
            (DriveSet::HOME, mover.home),
        ];
        let mut entries = Vec::new();
        for (tag, set) in sets {
            let Some(SetChange { moving, hurt }) = set else {
                continue;
            };
            let when = TagFilterData::new([FilterTag {
                name: DeclaredName::new(tag.name()).expect("an engine tag's name is declared"),
                negated: false,
            }]);
            let held = [
                moving.map(|change| (change, None)),
                hurt.map(|hurt| (hurt.change, Some(hurt.below))),
            ];
            entries.extend(
                held.into_iter()
                    .flatten()
                    .map(|(change, below)| UpgradeData {
                        triggers: Vec::new(),
                        all: false,
                        sources: NonZeroU32::MIN,
                        conflicts: Vec::new(),
                        when: Some(when.clone()),
                        below,
                        stays: false,
                        modifier: self.drives[&change].clone(),
                    }),
            );
        }
        entries
    }
}

#[cfg(test)]
mod tests;
