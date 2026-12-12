use campfire_math::Distance;
use campfire_values::{FilterTag, Speed, TagFilterData};
use campfire_vision::{StealthBreak, StealthData};

use crate::zero_hour::format::game_float;
use crate::zero_hour::format::ini::object_ini::ini_detector::IniDetector;
use crate::zero_hour::format::ini::object_ini::ini_stealth::{IniStealth, StealthLevel};
use crate::zero_hour::loss::dropped::Dropped;
use crate::zero_hour::loss::stealth_drop_cause::StealthDropCause;
use crate::zero_hour::rules::game_time;
use crate::zero_hour::rules::rules_names::RulesNames;
use crate::zero_hour::types::import_names::{NamedType, ProjectileNames};
use crate::zero_hour::types::stores::Stores;

/// Zero Hour's stealth and detection (stealth.md, A `StealthUpdate` is a stealth; stealth.md,
/// Camouflage is a tag; stealth.md, A `StealthDetectorUpdate` detects). It gives each type of a
/// `StealthUpdate` its `stealth`, and each type of a `StealthDetectorUpdate` the tag `detector` and
/// its range, as additions, and writes the modules it drops, by their object's name, to the
/// losses.
#[derive(Debug)]
pub(crate) struct StealthImport;

impl StealthImport {
    /// Converts the stealths and the detectors of the types of `names`, the projectiles aside,
    /// into the additions of `stores`, by the tags of `rules`.
    pub(crate) fn convert(rules: &RulesNames, names: &ProjectileNames<'_>, stores: &mut Stores) {
        for NamedType {
            name,
            object,
            imported,
        } in names.types()
        {
            if imported.is_projectile() {
                continue;
            }
            if let Some(stealth) = object.stealth() {
                match Self::stealth(stealth, rules) {
                    Ok(stealth) => stores.additions.type_mut(name).stealth = Some(stealth),
                    Err(cause) => stores.losses.drop(Dropped::of(&object.name, cause)),
                }
            }
            if let Some(detector) = object.detector() {
                match Self::detect_range(detector) {
                    Ok(range) => {
                        let added = stores.additions.type_mut(name);
                        added.tags.push(rules.detector.clone());
                        added.detect_range = range;
                    }
                    Err(cause) => stores.losses.drop(Dropped::of(&object.name, cause)),
                }
            }
        }
    }

    /// The stealth of `stealth`: its delay in the game's frames, its conditions as breaks, each
    /// shot of a slot the break `fire`, its speed past which it moves, and the tag `can_stealth`
    /// of `rules` required of a stealth that is not innate; an error for a field the engine does
    /// not convert, or a number it does not hold.
    fn stealth(stealth: &IniStealth, rules: &RulesNames) -> Result<StealthData, StealthDropCause> {
        let dropped = [
            (stealth.disguises, StealthDropCause::Disguise),
            (stealth.rider_stealth, StealthDropCause::RiderStealth),
            (stealth.tests_status, StealthDropCause::Status),
            (stealth.granted, StealthDropCause::Granted),
            (
                stealth.forbidden.holds(StealthLevel::NoBlackMarket),
                StealthDropCause::BlackMarket,
            ),
        ];
        if let Some(&(_, cause)) = dropped.iter().find(|(holds, _)| *holds) {
            return Err(cause);
        }
        let delay_ms =
            game_time::of_duration(stealth.delay_ms).map_err(|_| StealthDropCause::BadNumber)?;
        let mut breaks: Vec<StealthBreak> = Vec::new();
        for level in stealth.forbidden.iter() {
            let of = match level {
                StealthLevel::Attacking => StealthBreak::Attack,
                StealthLevel::Moving => StealthBreak::Move,
                StealthLevel::UsingAbility => StealthBreak::Cast,
                StealthLevel::FiringPrimary
                | StealthLevel::FiringSecondary
                | StealthLevel::FiringTertiary => StealthBreak::Fire,
                StealthLevel::TakingDamage => StealthBreak::Damage,
                StealthLevel::RidersAttacking => StealthBreak::Riders,
                StealthLevel::NoBlackMarket => unreachable!("a black market's stealth drops"),
            };
            if !breaks.contains(&of) {
                breaks.push(of);
            }
        }
        let speed_max = if stealth.move_threshold > 0.0 {
            let speed = game_float::to_num(stealth.move_threshold).ok();
            Some(
                speed
                    .and_then(Speed::new)
                    .ok_or(StealthDropCause::BadNumber)?,
            )
        } else {
            None
        };
        let requires = if stealth.innate {
            TagFilterData::default()
        } else {
            TagFilterData::new([FilterTag {
                name: rules.can_stealth.clone(),
                negated: false,
            }])
        };
        Ok(StealthData {
            delay_ms,
            breaks,
            speed_max,
            requires,
        })
    }

    /// How far `detector` detects, none for its object's sight; an error for a field the engine
    /// does not convert, or a range it does not hold.
    fn detect_range(detector: &IniDetector) -> Result<Option<Distance>, StealthDropCause> {
        let dropped = [
            (detector.limits_kinds, StealthDropCause::Kinds),
            (detector.starts_off, StealthDropCause::StartsOff),
            (detector.while_contained, StealthDropCause::Contained),
        ];
        if let Some(&(_, cause)) = dropped.iter().find(|(holds, _)| *holds) {
            return Err(cause);
        }
        if detector.range <= 0.0 {
            return Ok(None);
        }
        let range = game_float::to_num(detector.range).ok();
        range
            .and_then(Distance::new)
            .map(Some)
            .ok_or(StealthDropCause::BadNumber)
    }
}

#[cfg(test)]
mod tests;
