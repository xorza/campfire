use campfire_actions::ShotDamage;
use campfire_common::Tick;
use campfire_geometry::Shape;
use campfire_math::{Num, Vec3};
use campfire_sim::StableId;
use campfire_units::Due;
use campfire_values::{ActionId, Allegiance, Rank, UnitType};

use crate::damage::{Damage, DamageCause};
use crate::pass_queue::PassQueue;
use crate::shot_end::ShotEnd;
use crate::splash_shot::SplashShot;
use crate::swell::SwellShare;
use crate::weapon::Weapon;

/// A shot of a weapon its unit fires by itself, from no slot, at the first rank: a pulse's, a
/// defense's or a mine's. Its unit, of its type, at its place, for its allegiance, with the stats
/// its damage reads, the roll it drew, and the share of its splash's rings it reaches.
#[derive(Debug, Clone, Copy)]
pub(crate) struct OwnShot<'a> {
    pub(crate) source: StableId,
    pub(crate) unit_type: UnitType,
    pub(crate) place: Vec3,
    pub(crate) allegiance: Allegiance,
    pub(crate) action: ActionId,
    pub(crate) weapon: &'a Weapon,
    pub(crate) stats: &'a [Num],
    pub(crate) roll: Num,
    pub(crate) swell: SwellShare,
}

/// Where a shot of its own strikes: about its unit's place, or at a unit, about a point.
#[derive(Debug, Clone, Copy)]
pub(crate) enum ShotAt {
    Place(Vec3),
    Unit { unit: StableId, at: Vec3 },
}

impl OwnShot<'_> {
    /// Fires the shot at `struck` in `now`: its splash about where it strikes among `splashes`
    /// (`splash`), or a weapon of no splash's damage to the unit it strikes, in `queue`, but a
    /// suicide's, which strikes its unit alone; then its unit's suicide, if any; and the end of a
    /// weapon that ends where it strikes, among `ends`, which a match that runs scripts holds.
    pub(crate) fn fire(
        &self,
        struck: ShotAt,
        (splashes, ends): (&mut Due<SplashShot>, Option<&mut Due<ShotEnd>>),
        queue: &mut PassQueue,
        now: Tick,
    ) {
        if self.weapon.ends
            && let Some(ends) = ends
        {
            let (ShotAt::Place(at) | ShotAt::Unit { at, .. }) = struck;
            ends.push(self.end(at));
        }
        match struck {
            ShotAt::Place(at) | ShotAt::Unit { at, .. } if self.weapon.splash().is_some() => {
                splashes.push(self.splash(at).expect("a weapon of a splash splashes"));
            }
            ShotAt::Place(_) => {
                unreachable!("a weapon its unit fires at its place has a splash, by its rule")
            }
            // A suicide of no splash strikes its unit alone.
            ShotAt::Unit { .. } if self.weapon.suicide.is_some() => {}
            ShotAt::Unit { unit, .. } => queue.push_damage(
                Damage {
                    source: Some(self.source),
                    target: unit,
                    amount: self.damage().amount,
                    kind: self.weapon.kind,
                    cause: self.cause(),
                    action: Some(self.action),
                    depth: 0,
                    hit: None,
                },
                now,
            ),
        }
        if let Some(suicide) = self.suicide() {
            queue.push_damage(suicide, now);
        }
    }

    /// Its end, where it strikes about `at`: there, or at its unit's place for a splash at its
    /// source.
    pub(crate) fn end(&self, at: Vec3) -> ShotEnd {
        let at_source = self.weapon.splash().is_some_and(|splash| splash.at_source);
        ShotEnd {
            source: self.source,
            allegiance: self.allegiance,
            damage: self.damage(),
            at: if at_source { self.place } else { at },
        }
    }

    /// The weapon's splash, if it has one, as a hit of no projectile struck about `at`, or about
    /// its unit's place for a splash at its source.
    pub(crate) fn splash(&self, at: Vec3) -> Option<SplashShot> {
        let splash = self.weapon.splash()?;
        Some(SplashShot {
            source: self.source,
            allegiance: self.allegiance,
            damage: self.damage(),
            position: if splash.at_source { self.place } else { at },
            shape: Shape::POINT,
            kin: self.weapon.kin(Some(self.unit_type)),
            swell: self.swell,
        })
    }

    /// The damage its weapon's suicide deals its unit, if it spends it.
    pub(crate) fn suicide(&self) -> Option<Damage> {
        Damage::suicide(self.weapon, self.source, self.action, self.cause())
    }

    /// The damage it carries, at the first rank, for its unit's stats.
    fn damage(&self) -> ShotDamage {
        let rank = Rank::FIRST;
        ShotDamage {
            action: self.action,
            rank,
            amount: self.weapon.damage(self.stats, rank),
            outer: self.weapon.outer_amount(self.stats, rank),
            kind: self.weapon.kind,
            roll: self.roll,
        }
    }

    /// What deals its damage: an attack at the first rank, with its roll, for its allegiance.
    const fn cause(&self) -> DamageCause {
        DamageCause::Attack {
            roll: self.roll,
            rank: Rank::FIRST,
            allegiance: self.allegiance,
        }
    }
}
