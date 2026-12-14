use std::slice;

use campfire_actions::ActionBook;
use campfire_common::{DeclaredName, Ticks};
use campfire_declarations::{BookCx, BookError, ById, ByIdBuilder, PerId};
use campfire_math::Distance;
use campfire_names::Filters;
use campfire_units::UnitTypes;
use campfire_values::{ActionId, TimeTooLarge, UnitType};

use crate::attack_data::ClipRefill;
use crate::combat_data::CombatData;
use crate::defense_data::DefenseData;
use crate::error::{DefenseError, PulseError};
use crate::pulse_data::{PulseData, SpreadData, SwellData};
use crate::pulse_spread::PulseSpread;
use crate::swell::Swell;
use crate::weapon::Weapon;

/// The attacks a unit type's unit fires by itself whenever each is ready: in the order its
/// `combat.pulses` names them, each at its own place, then in the order of its `combat.defenses`,
/// each at the unit it tracks (04-capabilities/combat.md, A type may fire at its place;
/// 04-capabilities/combat.md, A type may defend with a weapon of its own).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pulses(Box<[Pulse]>);

/// A pulse: its attack, the ticks from its unit's spawn to its first shot, what it fires at, how
/// its splash swells and how its shots spread, if they do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pulse {
    pub action: ActionId,
    pub delay: Ticks,
    pub aim: PulseAim,
    pub swell: Option<Swell>,
    pub spread: Option<PulseSpread>,
}

/// What a pulse fires at: its unit's place, or, for a defense, the unit its scan tracks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PulseAim {
    Place,
    Defense(Defense),
}

/// A defense as the match runs it: its ranks of targets, the first first, each the filters any of
/// which selects a unit of it, never empty; the ticks between its scans, one at the least; and
/// how far from its unit's edge a scan looks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Defense {
    pub targets: Box<[Filters]>,
    pub scan: Ticks,
    pub scan_range: Distance,
}

impl PerId<UnitType> for Pulses {
    const SCRIPTS_ONLY: bool = false;
}

impl FromIterator<Pulse> for Pulses {
    fn from_iter<I: IntoIterator<Item = Pulse>>(pulses: I) -> Self {
        Self(pulses.into_iter().collect())
    }
}

impl<const N: usize> From<[Pulse; N]> for Pulses {
    fn from(pulses: [Pulse; N]) -> Self {
        Self::from_iter(pulses)
    }
}

impl<'a> IntoIterator for &'a Pulses {
    type Item = &'a Pulse;
    type IntoIter = slice::Iter<'a, Pulse>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl Pulses {
    pub fn iter(&self) -> slice::Iter<'_, Pulse> {
        self.0.iter()
    }

    /// Its first pulse that swells, whose delay and swell each of them shares, so its unit swells
    /// once (04-capabilities/combat.md, A pulse may swell).
    pub fn swelling(&self) -> Option<&Pulse> {
        self.iter().find(|pulse| pulse.swell.is_some())
    }

    /// Its defenses, in its type's order.
    pub fn defenses(&self) -> impl Iterator<Item = &Pulse> {
        let defends = |pulse: &&Pulse| matches!(pulse.aim, PulseAim::Defense(_));
        self.iter().filter(defends)
    }

    pub const fn len(&self) -> usize {
        self.0.len()
    }

    pub const fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The pulses of each unit type that stands with a `combat.pulses` or a `combat.defenses`, each
    /// an attack of its package: a pulse's of a splash and no projectile, a defense's of no
    /// projectile and no speed, either's clip, if any, refilled by time; a defense's targets of
    /// the match's tags. An error for a name the package or the match does not have, a weapon or
    /// targets that break the rule, a delay or a scan past the ticks a match counts, or a scan
    /// range below 0.
    pub fn book(cx: &BookCx<'_>) -> Result<ById<UnitType, Self>, BookError> {
        let actions = cx.book::<ActionBook>()?;
        let weapons = cx.book::<ById<ActionId, Weapon>>()?;
        let tags = cx.fact::<UnitTypes>()?.tags();
        let mut book = ByIdBuilder::default();
        for unit in cx.standing() {
            let Some(data) = unit.data.section::<CombatData>() else {
                continue;
            };
            if data.pulses.is_empty() && data.defenses.is_empty() {
                continue;
            }
            let named = |weapon: &DeclaredName| {
                let names = actions.names();
                names
                    .try_named((unit.package, weapon.as_str()))
                    .map_err(|name| unit.at().unknown(name))
            };
            let pulse = |data: &PulseData| {
                let PulseData {
                    weapon,
                    delay_ms,
                    swell,
                    spread,
                } = data;
                let action = named(weapon)?;
                let broken = |problem| unit.at().rule(problem);
                let held = weapons.get(action);
                if let Some(problem) = Self::problem(weapon, held) {
                    return Err(broken(problem));
                }
                if spread.is_some() && held.is_some_and(|held| held.clip_rules().is_some()) {
                    return Err(broken(PulseError::SpreadClip(weapon.clone())));
                }
                let ticks = |ms| cx.rate().ticks(ms).ok_or(TimeTooLarge);
                let delay = ticks(*delay_ms).map_err(|time| broken(PulseError::from(time)))?;
                let swell = swell.map(|SwellData { grow_ms, shrink_ms }| {
                    Ok::<_, TimeTooLarge>(Swell {
                        grow: ticks(grow_ms)?,
                        shrink: ticks(shrink_ms)?,
                    })
                });
                let swell = swell.transpose();
                let swell = swell.map_err(|time| broken(PulseError::from(time)))?;
                let spread = spread.map(|SpreadData { count, over_ms }| {
                    let over = ticks(over_ms).map_err(|time| broken(PulseError::from(time)))?;
                    Ok(PulseSpread { count, over })
                });
                Ok(Pulse {
                    action,
                    delay,
                    aim: PulseAim::Place,
                    swell,
                    spread: spread.transpose()?,
                })
            };
            let defense = |data: &DefenseData| {
                let DefenseData {
                    weapon,
                    targets,
                    scan_ms,
                    scan_range,
                } = data;
                let action = named(weapon)?;
                let broken = |problem| unit.at().rule(problem);
                if let Some(problem) = Self::defense_problem(weapon, weapons.get(action)) {
                    return Err(broken(problem));
                }
                if targets.is_empty() || targets.iter().any(Vec::is_empty) {
                    return Err(broken(DefenseError::NoTargets));
                }
                let targets = targets.iter().map(|rank| {
                    Filters::resolve(rank, tags).map_err(|unknown| unit.at().unknown(unknown))
                });
                let scan = cx.rate().duration(*scan_ms).ok_or(TimeTooLarge);
                let scan = scan.map_err(|time| broken(DefenseError::from(time)))?;
                let scan_range = Distance::new(*scan_range)
                    .ok_or_else(|| broken(DefenseError::NegativeRange))?;
                Ok(Pulse {
                    action,
                    delay: Ticks::ZERO,
                    swell: None,
                    spread: None,
                    aim: PulseAim::Defense(Defense {
                        targets: targets.collect::<Result<_, _>>()?,
                        scan,
                        scan_range,
                    }),
                })
            };
            let pulses = data.pulses.iter().map(pulse);
            let defenses = data.defenses.iter().map(defense);
            let pulses: Self = pulses.chain(defenses).collect::<Result<_, _>>()?;
            if let Some(first) = pulses.swelling() {
                let apart = |(pulse, _): &(&Pulse, &PulseData)| {
                    pulse.swell.is_some()
                        && (pulse.swell, pulse.delay) != (first.swell, first.delay)
                };
                if let Some((_, data)) = pulses.iter().zip(&data.pulses).find(apart) {
                    let weapon = data.weapon.clone();
                    return Err(unit.at().rule(PulseError::Swells(weapon)));
                }
            }
            book.set(unit.unit_type, pulses);
        }
        Ok(book.build())
    }

    /// What breaks the rule of a pulse of `name`, of `weapon`: a weapon of no splash, of a
    /// projectile or of a clip that refills at home, or no weapon at all.
    fn problem(name: &DeclaredName, weapon: Option<&Weapon>) -> Option<PulseError> {
        let Some(weapon) = weapon else {
            return Some(PulseError::NotAttack(name.clone()));
        };
        let home = weapon
            .clip_rules()
            .is_some_and(|clips| clips.iter().any(|clip| clip.refill == ClipRefill::Home));
        if weapon.splash().is_none() {
            Some(PulseError::NoSplash(name.clone()))
        } else if weapon.fires_projectile() {
            Some(PulseError::Projectile(name.clone()))
        } else if home {
            Some(PulseError::HomeClip(name.clone()))
        } else {
            None
        }
    }

    /// What breaks the rule of a defense of `name`, of `weapon`: a weapon of a projectile, of a
    /// speed or of a clip that refills at home, or no weapon at all.
    fn defense_problem(name: &DeclaredName, weapon: Option<&Weapon>) -> Option<DefenseError> {
        let Some(weapon) = weapon else {
            return Some(DefenseError::NotAttack(name.clone()));
        };
        let home = weapon
            .clip_rules()
            .is_some_and(|clips| clips.iter().any(|clip| clip.refill == ClipRefill::Home));
        if weapon.fires_projectile() {
            Some(DefenseError::Projectile(name.clone()))
        } else if weapon.is_slow() {
            Some(DefenseError::Slow(name.clone()))
        } else if home {
            Some(DefenseError::HomeClip(name.clone()))
        } else {
            None
        }
    }
}
