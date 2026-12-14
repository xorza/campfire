use std::collections::BTreeMap;

use crate::zero_hour::format::ini::weapon_ini::WeaponIni;
use crate::zero_hour::stages::combat_import::converted_shot::{ConvertedShot, WeaponShot};

/// Each action the import converts a game's weapon to, and how it shoots, by the weapon's name:
/// combat's, one weapon to an action of each set it serves, and a power's whose list fires the
/// weapon (09-zero-hour.md, A look follows its converted action; superweapons.md, The Nuclear
/// Missile is a cast of its missile).
#[derive(Debug, Default)]
pub(crate) struct ConvertedShots<'a>(BTreeMap<&'a str, Vec<ConvertedShot<'a>>>);

impl<'a> ConvertedShots<'a> {
    /// The actions of the weapon `weapon`, none for a weapon none converts.
    pub(crate) fn of(&self, weapon: &str) -> &[ConvertedShot<'a>] {
        self.0.get(weapon).map_or(&[], Vec::as_slice)
    }

    /// The particle systems the projectiles of `weapons` carry, of each weapon that some action
    /// fires a projectile of, its gated and carried ones among them.
    pub(crate) fn exhausts<'w>(&self, weapons: &'w WeaponIni) -> Vec<&'w str> {
        let fires = |name: &str| {
            let shots = self.of(name).iter();
            shots
                .clone()
                .any(|shot| matches!(shot.shot, WeaponShot::Projectile(_)))
        };
        let fired = weapons.weapons().iter().filter(|(name, _)| fires(name));
        fired
            .filter_map(|(_, weapon)| weapon.exhaust.as_deref())
            .collect()
    }
}

/// The shots of `shots`, each of its weapon's name, in their order.
impl<'a> FromIterator<(&'a str, ConvertedShot<'a>)> for ConvertedShots<'a> {
    fn from_iter<I: IntoIterator<Item = (&'a str, ConvertedShot<'a>)>>(shots: I) -> Self {
        let mut converted = Self::default();
        converted.extend(shots);
        converted
    }
}

impl<'a> Extend<(&'a str, ConvertedShot<'a>)> for ConvertedShots<'a> {
    fn extend<I: IntoIterator<Item = (&'a str, ConvertedShot<'a>)>>(&mut self, shots: I) {
        for (weapon, shot) in shots {
            self.0.entry(weapon).or_default().push(shot);
        }
    }
}
