use campfire_common::DeclaredName;
use campfire_math::Distance;
use campfire_values::Speed;
use campfire_vision::{StealthBreak, StealthData};

use crate::zero_hour::format::game_float;
use crate::zero_hour::format::ini::object_ini::ini_detector::IniDetector;
use crate::zero_hour::format::ini::object_ini::ini_stealth::{IniStealth, StealthLevel};
use crate::zero_hour::format::ini::object_ini::object_kinds::{KindMask, ObjectKind, ObjectKinds};
use crate::zero_hour::loss::dropped::Dropped;
use crate::zero_hour::loss::stealth_drop_cause::StealthDropCause;
use crate::zero_hour::rules::game_time;
use crate::zero_hour::rules::rules_names::RulesNames;
use crate::zero_hour::types::import_names::{NamedType, ProjectileNames};
use crate::zero_hour::types::stores::Stores;

/// A detector's conversion: how far it detects, none for its object's sight, and the tag of the
/// hidden it detects alone, none for every one.
#[derive(Debug)]
struct Detection {
    range: Option<Distance>,
    detects: Option<DeclaredName>,
}

/// Zero Hour's stealth and detection (09-zero-hour.md, A `StealthUpdate` is a stealth;
/// 09-zero-hour.md, Camouflage is a tag; 09-zero-hour.md, A `StealthDetectorUpdate` detects). It
/// gives each type of a `StealthUpdate` its `stealth`, and each type of a `StealthDetectorUpdate`
/// the tag `detector`, but of one that starts off, its range and the tag it detects alone, as
/// additions, and writes the modules
/// it drops, by their object's name, to the losses.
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
            // A disguise's stealth hides nothing: its power disguises its object
            // (04-capabilities/vision.md, A disguise is a look and a pass).
            if let Some(stealth) = object.stealth().filter(|stealth| !stealth.disguises) {
                match Self::stealth(stealth, rules) {
                    Ok(stealth) => stores.additions.type_mut(name).stealth = Some(stealth),
                    Err(cause) => stores.losses.drop(Dropped::of(&object.name, cause)),
                }
            }
            if let Some(detector) = object.detector() {
                match Self::detection(detector, rules) {
                    Ok(Detection { range, detects }) => {
                        let added = stores.additions.type_mut(name);
                        // One that starts off detects only once a battle plan gives it the tag
                        // (09-zero-hour.md, A plan's bonuses are its player's modifier).
                        if !detector.starts_off {
                            added.tags.push(rules.detector.clone());
                        }
                        added.detect_range = range;
                        added.detects = detects;
                    }
                    Err(cause) => stores.losses.drop(Dropped::of(&object.name, cause)),
                }
            }
        }
    }

    /// The stealth of `stealth`: its delay in the game's frames, its conditions as breaks, each
    /// shot of a slot the break `fire`, its speed past which it moves, and the tag `can_stealth` or
    /// `stealth_granted` of `rules` required of a stealth that is not innate
    /// (04-capabilities/vision.md, A stealth may need any of its tags); an error for a field the
    /// engine does not convert, or a number it does not hold.
    fn stealth(stealth: &IniStealth, rules: &RulesNames) -> Result<StealthData, StealthDropCause> {
        let dropped = [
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
            rules.innate_stealth.clone()
        } else {
            rules.camouflaged.clone()
        };
        Ok(StealthData {
            delay_ms,
            breaks,
            speed_max,
            requires,
            rider: stealth.rider_stealth,
        })
    }

    /// How far `detector` detects, none for its object's sight, and the tag of `rules` of the
    /// hidden it detects alone, the mines' for `ExtraRequiredKindOf = MINE`, none for every one
    /// (04-capabilities/vision.md, A detector may detect mines alone); an error for a field the
    /// engine does not convert, or a range it does not hold.
    fn detection(
        detector: &IniDetector,
        rules: &RulesNames,
    ) -> Result<Detection, StealthDropCause> {
        let mines = KindMask::of(ObjectKinds::of(&[ObjectKind::Mine]));
        let detects = match detector.required {
            KindMask::NONE => None,
            required if required == mines => Some(rules.mine.clone()),
            _ => return Err(StealthDropCause::Kinds),
        };
        let dropped = [
            (detector.forbids_kinds, StealthDropCause::Kinds),
            (detector.while_contained, StealthDropCause::Contained),
        ];
        if let Some(&(_, cause)) = dropped.iter().find(|(holds, _)| *holds) {
            return Err(cause);
        }
        if detector.range <= 0.0 {
            return Ok(Detection {
                range: None,
                detects,
            });
        }
        let range = game_float::to_num(detector.range).ok();
        let range = range
            .and_then(Distance::new)
            .ok_or(StealthDropCause::BadNumber)?;
        Ok(Detection {
            range: Some(range),
            detects,
        })
    }
}

#[cfg(test)]
mod tests;
