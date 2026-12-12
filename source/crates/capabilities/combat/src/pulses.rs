use std::iter::Copied;
use std::slice;

use campfire_actions::ActionBook;
use campfire_common::{DeclaredName, Ticks};
use campfire_declarations::{BookCx, BookError, BookPlace, ById, ByIdBuilder, PerId};
use campfire_names::UnknownName;
use campfire_values::{ActionId, Named, TimeTooLarge, UnitType};

use crate::attack_data::ClipRefill;
use crate::combat_data::CombatData;
use crate::error::PulseError;
use crate::pulse_data::PulseData;
use crate::weapon::Weapon;

/// The attacks a unit type's unit fires at its own place whenever each is ready, in the order its
/// `combat.pulses` names them (streams-fire-and-poison.md, A type may fire at its place).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pulses(Box<[Pulse]>);

/// A pulse: its attack, and the ticks from its unit's spawn to its first shot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pulse {
    pub action: ActionId,
    pub delay: Ticks,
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
    type Item = Pulse;
    type IntoIter = Copied<slice::Iter<'a, Pulse>>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl Pulses {
    pub fn iter(&self) -> Copied<slice::Iter<'_, Pulse>> {
        self.0.iter().copied()
    }

    pub const fn len(&self) -> usize {
        self.0.len()
    }

    pub const fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The pulses of each unit type that stands with a `combat.pulses`, each an attack of its
    /// package of a splash and no projectile, whose clip, if any, refills by time; an error for a
    /// name the package does not have, a weapon that breaks the rule, or a delay past the ticks
    /// a match counts.
    pub fn book(cx: &BookCx<'_>) -> Result<ById<UnitType, Self>, BookError> {
        let actions = cx.book::<ActionBook>()?;
        let weapons = cx.book::<ById<ActionId, Weapon>>()?;
        let mut book = ByIdBuilder::default();
        for unit in cx.standing() {
            let Some(data) = unit.data.section::<CombatData>() else {
                continue;
            };
            if data.pulses.is_empty() {
                continue;
            }
            let at = || BookPlace::UnitType(unit.place());
            let pulse = |data: &PulseData| {
                let PulseData { weapon, delay_ms } = data;
                let names = actions.names();
                let action = names
                    .named((unit.package, weapon.as_str()))
                    .ok_or_else(|| {
                        let unknown = UnknownName::new(ActionId::NAMES, weapon);
                        BookError::unknown(unit.package, at(), unknown)
                    })?;
                let broken = |problem| BookError::rule(unit.package, at(), problem);
                if let Some(problem) = Self::problem(weapon, weapons.get(action)) {
                    return Err(broken(problem));
                }
                let delay = cx.rate().ticks(*delay_ms).ok_or(TimeTooLarge);
                let delay = delay.map_err(|time| broken(PulseError::from(time)))?;
                Ok(Pulse { action, delay })
            };
            let pulses = data.pulses.iter().map(pulse).collect::<Result<_, _>>()?;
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
}
