use std::num::{NonZeroU16, NonZeroU64};

use campfire_common::Ticks;
use campfire_declarations::PerId;
use campfire_geometry::Volume;
use campfire_math::{Distance, Num, Rounding, SinCos, Vec3};
use campfire_units::StatId;
use campfire_values::{
    ActionId, DamageKind, DeathKind, ModifierId, NameId, Rank, Speed, Tag, TagSet, UnitType,
};

use campfire_names::Filter;
use serde::{Deserialize, Serialize};

use crate::armor::Armor;
use crate::attack_data::{ClipRefill, PreAttackEach};
use crate::bonus_stats::BonusStats;
use crate::error::CombatDataError;
use crate::per_rank::PerRank;

/// What makes an action of kind `attack` a weapon, as the match runs it: where its rate and its
/// damage come from, the kind of damage it deals, how its hit reaches its target, its splash, the
/// filter of the targets it prefers, its clip at each rank, its bound of pitch, and its shot
/// streak, if it has them. Its cases hold what the load's rules list: a bonus only beside a period
/// or an amount of its own, a speed only with no projectile, a scatter of a projectile only with
/// one that flies to a point.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Weapon {
    pub(crate) rate: Rate,
    pub(crate) damage: WeaponDamage,
    pub kind: DamageKind,
    /// The kind of the deaths it deals (04-capabilities/combat.md, A death has a kind).
    pub(crate) death: DeathKind,
    pub(crate) delivery: WeaponDelivery,
    /// Where its projectile aims about its target, or its hit of none misses it
    /// (04-capabilities/combat.md, An attack may scatter).
    pub(crate) scatter: Option<Scatter>,
    pub(crate) splash: Option<Splash>,
    pub(crate) prefers: Option<Filter>,
    pub(crate) clip: Option<PerRank<ClipRule>>,
    pub pitch: Option<Pitch>,
    pub streak: Option<Streak>,
    pub(crate) pre_attack: Option<PreAttackRule>,
    pub(crate) aim: Option<Num>,
    /// The meters about its attacker's center within which a shot of it at a unit calls for help
    /// (04-capabilities/combat.md, An attack may ask for help).
    pub(crate) assist: Option<Distance>,
    /// The damage its unit takes as its hit lands, a suicide's, in place of its hit's own when it
    /// has no splash (04-capabilities/combat.md, An attack may spend its unit).
    pub(crate) suicide: Option<Num>,
    /// Whether its shot of no projectile runs its action's `on_end` where it strikes, a fact of
    /// the load (04-capabilities/combat.md, A weapon's end may run a list).
    pub(crate) ends: bool,
}

/// A weapon's pre-attack as the match runs it (04-capabilities/combat.md, A pre-attack): its
/// ticks at each rank, and what starts it again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreAttackRule {
    pub(crate) ticks: PerRank<Ticks>,
    pub(crate) each: PreAttackEach,
}

/// A weapon's splash as the match runs it (04-capabilities/combat.md, An attack may splash):
/// where its projectile ends, or about its target as a hit of no projectile lands, its damage to
/// each living unit `affects` selects, by its relation and its tags, whose volume lies within
/// `radius` meters, and to its source unless `spares_source`; and its outer ring, if it has one.
/// With `at_source`, it goes off about its source's place as its hit lands, and with
/// `spares_kin`, it spares its source's allies of its source's type (04-capabilities/combat.md, A
/// splash may go off at its source; 04-capabilities/combat.md, A splash may spare its kin).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Splash {
    pub(crate) radius: Distance,
    pub(crate) affects: Filter,
    pub(crate) spares_source: bool,
    pub(crate) at_source: bool,
    pub(crate) spares_kin: bool,
    pub(crate) outer: Option<OuterRing>,
}

/// A splash's outer ring (04-capabilities/combat.md, A splash may have an outer ring): its radius,
/// past its splash's, its amount at each rank, and the radius at which its splash's amount falls
/// to 0, if it falls (04-capabilities/combat.md, A ring may fall off).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OuterRing {
    pub(crate) radius: Distance,
    pub(crate) amounts: PerRank<Num>,
    pub(crate) fall: Option<Distance>,
}

impl OuterRing {
    /// What a unit in it takes whose center lies `distance` meters from its splash's point on the
    /// ground, which only a ring that falls measures, of a splash of `radius` that deals `full` and
    /// a ring that deals `ring`: the ring's amount, or, of a ring that falls, the more of it and
    /// the splash's amount less its share of the way from the splash's radius to the fall's,
    /// rounded once to the nearest, as Zero Hour's `NeutronMissileSlowDeathBehavior::doBlast`
    /// deals its blast.
    pub(crate) fn amount_at(
        &self,
        distance: impl FnOnce() -> Num,
        radius: Distance,
        amounts: RingAmounts,
    ) -> Num {
        let RingAmounts { full, ring } = amounts;
        let Some(fall) = self.fall else {
            return ring;
        };
        let distance = distance();
        let span = fall.get() - radius.get();
        debug_assert!(span > Num::ZERO, "a ring falls past its splash's radius");
        let left = (fall.get() - distance.max(radius.get())).max(Num::ZERO);
        let fallen = full
            .checked_mul_div(left, span, Rounding::NearestEven)
            .expect("a share of an amount fits");
        fallen.max(ring)
    }
}

/// What a shot's splash deals: `full` within its radius, and `ring` in its outer ring.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RingAmounts {
    pub(crate) full: Num,
    pub(crate) ring: Num,
}

/// A weapon's shot streak (04-capabilities/combat.md, A shot streak gives a stage's modifier): the
/// ticks after the weapon is ready again that a streak holds without a shot, its stages, their
/// shots strictly growing, and its fall, if it has one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Streak {
    pub(crate) coast: Ticks,
    pub(crate) stages: Stages,
    pub(crate) fall: Option<StreakFall>,
}

/// A streak's stages (04-capabilities/combat.md, A streak has 256 stages at most): one at least,
/// their shots strictly growing, as `new`, the one way to make them, holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Stages(Box<[StreakStage]>);

/// The place of a stage among its streak's `Stages`: one `first`, `next` or `capped` gave is of
/// the stages that gave it, and a decoded one is held by `Stages::holds`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub(crate) struct StageIndex(u8);

impl Stages {
    /// The most stages a streak has, as many as a `StageIndex` tells apart.
    pub(crate) const MOST: usize = 256;

    /// The stages `stages` gives, in their order; `CombatDataError::Stages` for none, for more
    /// than `MOST`, and for shots that do not strictly grow.
    pub(crate) fn new(
        stages: impl IntoIterator<Item = StreakStage>,
    ) -> Result<Self, CombatDataError> {
        let stages: Box<[StreakStage]> = stages.into_iter().collect();
        let counted = (1..=Self::MOST).contains(&stages.len());
        let grow = stages.is_sorted_by(|low, high| low.shots < high.shots);
        if counted && grow {
            Ok(Self(stages))
        } else {
            Err(CombatDataError::Stages)
        }
    }

    pub(crate) const fn first(&self) -> StageIndex {
        StageIndex(0)
    }

    /// The stage after `at`, but for the last.
    pub(crate) fn next(&self, at: StageIndex) -> Option<StageIndex> {
        let next = at.0.checked_add(1).map(StageIndex);
        next.filter(|&next| self.holds(next))
    }

    /// The stage `at`, or the last for one past it, as a stage of another weapon's streak may
    /// be.
    pub(crate) fn capped(&self, at: StageIndex) -> StageIndex {
        let last = u8::try_from(self.0.len() - 1).expect("256 stages at most");
        StageIndex(at.0.min(last))
    }

    /// The stage `at`, one of these stages.
    pub(crate) fn get(&self, at: StageIndex) -> &StreakStage {
        &self.0[usize::from(at.0)]
    }

    /// Whether `at` is one of these stages.
    pub(crate) fn holds(&self, at: StageIndex) -> bool {
        usize::from(at.0) < self.0.len()
    }
}

/// A streak's fall (04-capabilities/combat.md, A streak's fall holds a modifier): the modifier its
/// unit holds from a fall of its stage, and the ticks after a fall past the coast it holds
/// without a shot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct StreakFall {
    pub(crate) modifier: ModifierId,
    pub(crate) hold: Ticks,
}

/// A stage of a streak: the shots in a row past which its unit holds `modifier`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct StreakStage {
    pub(crate) shots: u32,
    pub(crate) modifier: ModifierId,
}

/// Where a weapon's rate comes from: a place among its unit's stats, its attacks a second, or its
/// own time from one attack's start to the next at each rank, a tick at least, of which each
/// attack draws its own up to its most when it has one, at least its least at each rank, with the
/// stats that speed it, if any does (04-capabilities/combat.md, A weapon's own period may speed up
/// by a stat; 09-zero-hour.md, The Scud Storm is an attack its power orders).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rate {
    Stat(StatId),
    Period {
        ticks: PerRank<Ticks>,
        most: Option<PerRank<Ticks>>,
        bonus: Option<BonusStats>,
    },
}

/// Where a weapon's damage comes from: a place among its unit's stats, or its own amount at each
/// rank, at least 0, with the stats that scale it, if any does (04-capabilities/combat.md, One
/// bonus scales both rings).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WeaponDamage {
    Stat(StatId),
    Amount {
        amounts: PerRank<Num>,
        bonus: Option<BonusStats>,
    },
}

/// How a weapon's hit reaches its target: at once; after the time its speed takes over the
/// distance, with no projectile (04-capabilities/combat.md, A slow weapon delays its damage); or
/// by the projectile its action launches, whose clip may aim at a pattern's places.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WeaponDelivery {
    AtOnce,
    Slow(Speed),
    Projectile { pattern: Option<Pattern> },
}

/// What a weapon's period is asked of: a unit of stats `stats`, the weapon at `rank`, of a windup
/// of `windup`, at `hz` ticks a second.
#[derive(Debug, Clone, Copy)]
pub struct PeriodAsk<'a> {
    pub stats: &'a [Num],
    pub rank: Rank,
    pub windup: Ticks,
    pub hz: u32,
}

/// A weapon's pattern as the match runs it (09-zero-hour.md, The Scud Storm is an attack its
/// power orders): the offsets about its target on the ground, each its point times its scale,
/// rounded once at the load, at most `PatternData::MOST_POINTS`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pattern {
    pub(crate) offsets: Box<[[Num; 2]]>,
}

impl Pattern {
    /// The place among its offsets of a shot of a clip whose shots aimed at the places `used`,
    /// a bit each: the one at `draw`'s pick among those unused, in their order, as Zero Hour's
    /// `Weapon::privateFireWeapon` draws among its unused `ScatterTarget`s; none once the clip
    /// used them all, as such a shot aims at its target.
    pub fn place(&self, used: u64, draw: impl FnOnce(NonZeroU64) -> u64) -> Option<u8> {
        let all = u64::MAX >> (u64::BITS - self.places());
        let unused = all & !used;
        let left = NonZeroU64::new(u64::from(unused.count_ones()))?;
        let pick = draw(left);
        debug_assert!(pick < left.get(), "a draw below its bound");
        let mut free = unused;
        for _ in 0..pick {
            free &= free - 1;
        }
        Some(u8::try_from(free.trailing_zeros()).expect("64 places at most"))
    }

    /// The count of its places, 1 to 64.
    pub fn places(&self) -> u32 {
        u32::try_from(self.offsets.len()).expect("64 places at most")
    }

    /// The point of the ground its offset at `place` aims at about `position`.
    pub fn point(&self, place: u8, position: Vec3) -> Vec3 {
        let [x, z] = self.offsets[usize::from(place)];
        Vec3::new(position.x + x, Num::ZERO, position.z + z)
    }
}

/// A weapon's clip at one rank: the shots it fires before it reloads, the ticks of its reload,
/// and how it refills.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClipRule {
    pub shots: NonZeroU16,
    pub reload: Ticks,
    pub refill: ClipRefill,
}

/// How far from its target's ground point a weapon's projectile may aim
/// (04-capabilities/combat.md, An attack may scatter): `radius`, and for a target of a tag of
/// `tags`, the largest of their radii more.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scatter {
    pub(crate) radius: Num,
    pub(crate) tags: Box<[ScatterTag]>,
}

/// A scattered shot: the point of the ground it aims at, and how far that lies from its target's
/// ground point, its radius times its draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ScatteredShot {
    pub(crate) point: Vec3,
    pub(crate) miss: Num,
}

/// A tag a scatter widens at, and its radius.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ScatterTag {
    pub(crate) tag: Tag,
    pub(crate) radius: Num,
}

/// The pitches a weapon's target lies within (04-capabilities/combat.md, An attack may bound its
/// pitch): the sines and cosines of its least and its most, fixed at the load.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pitch {
    pub(crate) low: SinCos,
    pub(crate) high: SinCos,
}

impl Scatter {
    /// Its radius at a target of `tags`.
    pub fn radius(&self, tags: TagSet) -> Num {
        let widest = self.tags.iter().filter(|tag| tags.contains(tag.tag));
        self.radius + widest.map(|tag| tag.radius).max().unwrap_or(Num::ZERO)
    }

    /// The shot at a unit at `position` of `tags`, when its radius there is above 0: at the
    /// point of the ground at a distance from the unit's ground point of the radius times the
    /// first of `draw`'s fractions, its miss, rounded once, at an angle of a turn times the
    /// second, from `x` toward `−z` as a facing turns, each axis's offset the product of the
    /// radius, the fraction and the angle's cosine or sine rounded once, as Zero Hour's
    /// `fireWeaponTemplate` scatters a shot. None at a radius of 0, which draws nothing.
    pub(crate) fn shot(
        &self,
        position: Vec3,
        tags: TagSet,
        draw: impl FnOnce() -> [Num; 2],
    ) -> Option<ScatteredShot> {
        let radius = self.radius(tags);
        if radius <= Num::ZERO {
            return None;
        }
        let [distance, turn] = draw();
        debug_assert!(
            [distance, turn]
                .iter()
                .all(|draw| (Num::ZERO..Num::ONE).contains(draw)),
            "a draw is a fraction"
        );
        let SinCos { sin, cos } = SinCos::of_degrees(Num::int(360) * turn);
        let offset = |axis: Num| {
            radius
                .checked_mul_mul(distance, axis, Rounding::NearestEven)
                .expect("a scatter's offset is within its radius")
        };
        let x = position.x + offset(cos);
        let z = position.z - offset(sin);
        let miss = radius
            .checked_mul(distance, Rounding::NearestEven)
            .expect("a miss is within its radius");
        Some(ScatteredShot {
            point: Vec3::new(x, Num::ZERO, z),
            miss,
        })
    }
}

impl Pitch {
    /// The bound of `low` and `high` degrees, as the load reads them.
    pub fn of(low: Num, high: Num) -> Self {
        Self {
            low: SinCos::of_degrees(low),
            high: SinCos::of_degrees(high),
        }
    }

    /// Whether `target` lies within its pitches from the point `from`, against the ground plane,
    /// as Zero Hour's `Weapon::isWithinTargetPitch` measures a target: the pitches from `from` to
    /// the volume's bottom and to its top, at its place on the ground plane, meet its least and
    /// its most. A pitch `φ`, its rise `y` over its run on the ground `r`, is at least `θ` exactly
    /// when `sin(φ − θ) ≥ 0`, so `y cos θ ≥ r sin θ`, the run to the nearest bit and each product
    /// exact.
    pub fn reaches(&self, from: Vec3, target: &Volume) -> bool {
        let bottom = target.base().position;
        let top = i128::from((bottom.y + target.height()).to_bits());
        let run = i128::from(from.ground_offset(bottom).length().to_bits());
        let side = |bound: SinCos, height: i128| {
            let rise = height - i128::from(from.y.to_bits());
            rise * i128::from(bound.cos.to_bits()) - run * i128::from(bound.sin.to_bits())
        };
        side(self.low, top) >= 0 && side(self.high, i128::from(bottom.y.to_bits())) <= 0
    }
}

impl Weapon {
    /// Its splash, if it has one.
    pub const fn splash(&self) -> Option<&Splash> {
        self.splash.as_ref()
    }

    /// The type whose allies of it its splash spares as its source's kin, `source`'s, when its
    /// splash spares them (04-capabilities/combat.md, A splash may spare its kin).
    pub(crate) fn kin(&self, source: Option<UnitType>) -> Option<UnitType> {
        self.splash.as_ref().filter(|splash| splash.spares_kin)?;
        source
    }

    /// Its scatter, if it has one.
    pub const fn scatter(&self) -> Option<&Scatter> {
        self.scatter.as_ref()
    }

    /// Its projectile's pattern, if it has one.
    pub const fn pattern(&self) -> Option<&Pattern> {
        match &self.delivery {
            WeaponDelivery::Projectile { pattern, .. } => pattern.as_ref(),
            WeaponDelivery::AtOnce | WeaponDelivery::Slow(_) => None,
        }
    }

    /// Whether its action launches a projectile.
    pub const fn fires_projectile(&self) -> bool {
        matches!(self.delivery, WeaponDelivery::Projectile { .. })
    }

    /// Whether its speed delays its hit.
    pub const fn is_slow(&self) -> bool {
        matches!(self.delivery, WeaponDelivery::Slow(_))
    }

    /// The ticks from the start of one attack to the next at the earliest, as `ask` asks: its own
    /// period, of its least ticks plus `draw`'s pick below the count from its least to its most
    /// when it has one, which only such a period calls, sped by its rate bonus, or the tick rate
    /// over its rate exactly, rounded up, at least one bit of a second; either longer than its
    /// windup.
    pub fn period(&self, ask: PeriodAsk<'_>, draw: impl FnOnce(NonZeroU64) -> u64) -> Ticks {
        let PeriodAsk {
            stats,
            rank,
            windup,
            hz,
        } = ask;
        let period = match &self.rate {
            Rate::Period { ticks, most, .. } => {
                let least = *ticks.at(rank);
                let span = most
                    .as_ref()
                    .map_or(0, |most| most.at(rank).get() - least.get());
                let drawn = match NonZeroU64::new(span) {
                    Some(span) => least.get() + draw(span.saturating_add(1)),
                    None => least.get(),
                };
                self.sped(stats, Ticks::new(drawn))
            }
            Rate::Stat(rate) => {
                let rate = stats.get(rate.index()).copied().unwrap_or(Num::ZERO);
                // A count of ticks, not a number: up to 2³² · 2²⁴ at the least rate, past a `Num`.
                let rate = i128::from(rate.to_bits().max(1));
                let ticks = Rounding::Ceiling.divide(i128::from(hz) << Num::FRAC_BITS, rate);
                Ticks::new(u64::try_from(ticks).expect("2⁵⁶ ticks at most"))
            }
        };
        Ticks::new(period.get().max(windup.get() + 1))
    }

    /// The ticks its hit lands after its shot at a target `distance` meters away, at `hz` ticks a
    /// second (04-capabilities/combat.md, A slow weapon delays its damage): ⌈`d` ÷ `s`⌉, for `s`
    /// its speed a tick, and none when `d` ÷ `s` is below 1, as Zero Hour's `fireWeaponTemplate`
    /// deals such a hit at once; none for a weapon of no speed. Exact: `d` ÷ `s` is `d · hz` over
    /// its speed a second, in bits.
    pub fn delay(&self, distance: Num, hz: u32) -> Option<Ticks> {
        let WeaponDelivery::Slow(speed) = self.delivery else {
            return None;
        };
        let speed = i128::from(speed.get().to_bits());
        let scaled = i128::from(distance.to_bits()) * i128::from(hz);
        (scaled >= speed).then(|| {
            let ticks = Rounding::Ceiling.divide(scaled, speed);
            Ticks::new(u64::try_from(ticks).expect("a delay within the world's bound"))
        })
    }

    /// The damage it deals at `rank` for a unit of stats `stats`: its own amount under its damage
    /// bonus, or its stat, not negative.
    pub fn damage(&self, stats: &[Num], rank: Rank) -> Num {
        match &self.damage {
            WeaponDamage::Amount { amounts, .. } => self.bonused(stats, *amounts.at(rank)),
            WeaponDamage::Stat(damage) => {
                let damage = stats.get(damage.index()).copied();
                damage.unwrap_or(Num::ZERO).max(Num::ZERO)
            }
        }
    }

    /// The amount its splash's outer ring deals at `rank` for a unit of stats `stats`, under its
    /// damage bonus, if it has one.
    pub(crate) fn outer_amount(&self, stats: &[Num], rank: Rank) -> Option<Num> {
        let outer = self.splash()?.outer.as_ref()?;
        Some(self.bonused(stats, *outer.amounts.at(rank)))
    }

    /// What it would deal at `rank` for a unit of stats `stats` to a target of `armor`, its damage
    /// as the armor takes its kind, the whole for none (04-capabilities/combat.md, An estimate is
    /// the weapon's damage as the armor takes it).
    pub(crate) fn estimate(&self, stats: &[Num], rank: Rank, armor: Option<Armor<'_>>) -> Num {
        let damage = self.damage(stats, rank);
        armor.map_or(damage, |armor| armor.take(self.kind, damage))
    }

    /// Whether it prefers a target of `tags`, which its filter of preference selects.
    pub(crate) fn prefers(&self, tags: TagSet) -> bool {
        self.prefers
            .is_some_and(|prefers| prefers.selects_tags(tags))
    }

    /// `amount` times 1 plus the value of its damage bonus for a unit of stats `stats`, from the
    /// exact product, rounded once, as Zero Hour's weapon bonus scales its primary and its
    /// secondary damage alike (04-capabilities/combat.md, One bonus scales both rings); a factor
    /// below 0 counts as 0, and one past the range of numbers saturates.
    fn bonused(&self, stats: &[Num], amount: Num) -> Num {
        let WeaponDamage::Amount {
            bonus: Some(bonus), ..
        } = &self.damage
        else {
            return amount;
        };
        let bonus = bonus.value(stats);
        let factor = Num::ONE
            .checked_add(bonus)
            .unwrap_or(Num::MAX)
            .max(Num::ZERO);
        amount.saturating_mul(factor, Rounding::NearestEven)
    }

    /// Whether it fires in clips, at every rank.
    pub const fn has_clip(&self) -> bool {
        self.clip.is_some()
    }

    /// Its clip at each rank, by the rank's place, if it has one.
    pub fn clip_rules(&self) -> Option<&[ClipRule]> {
        self.clip.as_ref().map(PerRank::as_slice)
    }

    /// The shots of its clip at `rank`, if it has one.
    pub fn clip_shots(&self, rank: Rank) -> Option<NonZeroU16> {
        Some(self.clip.as_ref()?.at(rank).shots)
    }

    /// Its clip at `rank`, if it has one, its reload sped by its rate bonus for a unit of stats
    /// `stats`.
    pub fn clip(&self, stats: &[Num], rank: Rank) -> Option<ClipRule> {
        let clip = *self.clip.as_ref()?.at(rank);
        Some(ClipRule {
            reload: self.sped(stats, clip.reload),
            ..clip
        })
    }

    /// `ticks` of its own, for a unit of stats `stats`, divided by 1 plus the value of its rate
    /// bonus and rounded down, as Zero Hour's `getDelayBetweenShots` floors its frames over its
    /// rate of fire (04-capabilities/combat.md, A weapon's own period may speed up by a
    /// stat); a divisor below one bit counts as one bit, and the ticks stop at 2⁵⁶, as long as
    /// the stat rate's longest period.
    fn sped(&self, stats: &[Num], ticks: Ticks) -> Ticks {
        let Rate::Period {
            bonus: Some(bonus), ..
        } = &self.rate
        else {
            return ticks;
        };
        let bonus = bonus.value(stats);
        let divisor = (i128::from(Num::ONE.to_bits()) + i128::from(bonus.to_bits())).max(1);
        let sped = (i128::from(ticks.get()) << Num::FRAC_BITS) / divisor;
        Ticks::new(u64::try_from(sped.min(1 << 56)).expect("2⁵⁶ ticks at most"))
    }
}

impl Splash {
    /// The farthest it reaches: its outer ring's radius, or its own.
    pub(crate) fn reach(&self) -> Distance {
        self.outer
            .as_ref()
            .map_or(self.radius, |outer| outer.radius)
    }
}

impl PerId<ActionId> for Weapon {
    const SCRIPTS_ONLY: bool = false;
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use std::collections::BTreeMap;

    use bevy_ecs::world::World;
    use campfire_actions::internals::TestAction;
    use campfire_actions::{ActionKind, ActionRange, Actions, Aim, RangeBonus};
    use campfire_common::Ticks;
    use campfire_declarations::ById;
    use campfire_declarations::internals::BookLoad;
    use campfire_geometry::MAX_BOUND;
    use campfire_math::{Distance, Num};
    use campfire_names::{Filter, Filters};
    use campfire_players::ResourceAmount;
    use campfire_stats::{StatRule, Stats};
    use campfire_units::{PoolCost, StatId};
    use campfire_values::{ActionId, DamageKind, DeathKind, ModifierId, Speed, Stat, UnitType};

    use crate::Combat;
    use crate::attack_data::PreAttackEach;
    use crate::per_rank::PerRank;
    use crate::weapon::{
        ClipRule, OuterRing, Pattern, Pitch, PreAttackRule, Rate, Scatter, Splash, Stages, Streak,
        StreakFall, StreakStage, Weapon, WeaponDamage, WeaponDelivery,
    };

    impl Rate {
        /// A period of its own of `ticks` at each rank, which no stat speeds.
        pub fn period(ticks: impl IntoIterator<Item = Ticks>) -> Self {
            Self::Period {
                ticks: PerRank::of(ticks),
                most: None,
                bonus: None,
            }
        }
    }

    impl WeaponDamage {
        /// An amount of its own of `amounts` at each rank, which no stat scales.
        pub fn amount(amounts: impl IntoIterator<Item = Num>) -> Self {
            Self::Amount {
                amounts: PerRank::of(amounts),
                bonus: None,
            }
        }
    }

    impl PreAttackRule {
        /// A pre-attack of `ticks` at each rank, started again `each`.
        pub fn new(ticks: impl IntoIterator<Item = Ticks>, each: PreAttackEach) -> Self {
            Self {
                ticks: PerRank::of(ticks),
                each,
            }
        }
    }

    impl Splash {
        /// A splash of `radius` to the units `affects` selects, and to its source unless
        /// `spares_source`; `None` for a radius below 0 or past `MAX_BOUND`.
        pub fn new(radius: Num, affects: Filter, spares_source: bool) -> Option<Self> {
            let radius = Distance::new(radius).filter(|radius| radius.get() <= MAX_BOUND)?;
            Some(Self {
                radius,
                affects,
                spares_source,
                at_source: false,
                spares_kin: false,
                outer: None,
            })
        }

        /// The same splash about its source's place.
        #[must_use]
        pub fn at_source(self) -> Self {
            Self {
                at_source: true,
                ..self
            }
        }

        /// The same splash sparing its source's allies of its source's type.
        #[must_use]
        pub fn sparing_kin(self) -> Self {
            Self {
                spares_kin: true,
                ..self
            }
        }

        /// The same splash with an outer ring of `radius` dealing `amounts` at each rank; `None`
        /// for a ring not past its radius or past `MAX_BOUND`.
        #[must_use]
        pub fn with_outer(
            self,
            radius: Num,
            amounts: impl IntoIterator<Item = Num>,
        ) -> Option<Self> {
            let radius = Distance::new(radius).filter(|&outer| self.radius < outer)?;
            (radius.get() <= MAX_BOUND).then(|| Self {
                outer: Some(OuterRing {
                    radius,
                    amounts: PerRank::of(amounts),
                    fall: None,
                }),
                ..self
            })
        }

        /// The same splash, its outer ring's falling to 0 at `fall` meters.
        #[must_use]
        pub fn falling(self, fall: Num) -> Self {
            let outer = self.outer.expect("a splash that falls has an outer ring");
            let fall = Distance::new(fall).filter(|&fall| self.radius < fall);
            Self {
                outer: Some(OuterRing {
                    fall: Some(fall.expect("a ring falls past its splash's radius")),
                    ..outer
                }),
                ..self
            }
        }
    }

    impl Streak {
        /// A streak of `coast` and of `stages`, each its shots and its modifier: 256 at most,
        /// their shots strictly growing.
        pub fn new(coast: Ticks, stages: &[(u32, ModifierId)]) -> Self {
            let stages = stages
                .iter()
                .map(|&(shots, modifier)| StreakStage { shots, modifier });
            Self {
                coast,
                stages: Stages::new(stages).expect("a streak's stages"),
                fall: None,
            }
        }

        /// It, with a fall of `modifier` held `hold` ticks after a fall past the coast.
        #[must_use]
        pub fn with_fall(self, modifier: ModifierId, hold: Ticks) -> Self {
            Self {
                fall: Some(StreakFall { modifier, hold }),
                ..self
            }
        }
    }

    /// A weapon tests arm units with: what it aims at, its range, its minimum, the ground it lets
    /// rise above its line, its windup, the type of the
    /// homing projectile it fires, if it fires one, where its rate and its damage come from, the
    /// stat that speeds its own period, the kind of its damage, the filter of the targets it
    /// prefers, its clip, its cost in pools and in a player resource, and its splash, its
    /// scatter's radius, its bound of pitch, its speed, its streak, its pre-attack and the bearing
    /// its attacker aims within, at its one rank.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct TestWeapon {
        pub aim: Filters,
        pub range: ActionRange,
        pub min_range: Option<Distance>,
        pub clear_line: Option<Distance>,
        pub windup: Ticks,
        pub projectile: Option<UnitType>,
        pub rate: Rate,
        pub range_bonus: Option<RangeBonus>,
        pub damage: WeaponDamage,
        pub kind: DamageKind,
        pub prefers: Option<Filter>,
        pub clip: Option<ClipRule>,
        pub cost: PoolCost,
        pub resource_cost: Option<ResourceAmount>,
        pub splash: Option<Splash>,
        pub scatter: Option<Num>,
        pub pattern: Option<Box<[[Num; 2]]>>,
        pub pitch: Option<Pitch>,
        pub speed: Option<Speed>,
        pub streak: Option<Streak>,
        pub pre_attack: Option<PreAttackRule>,
        pub aim_deg: Option<Num>,
        pub assist: Option<Distance>,
        pub suicide: Option<Num>,
    }

    impl TestWeapon {
        /// A melee weapon at `aim` within `range` that winds up `windup`, of the first two stats'
        /// rate and damage, of the first damage kind, costing nothing.
        pub fn new(aim: impl Into<Filters>, range: ActionRange, windup: Ticks) -> Self {
            Self {
                aim: aim.into(),
                range,
                min_range: None,
                clear_line: None,
                windup,
                projectile: None,
                rate: Rate::Stat(StatId::new(0)),
                range_bonus: None,
                damage: WeaponDamage::Stat(StatId::new(1)),
                kind: DamageKind::new(0),
                prefers: None,
                clip: None,
                cost: PoolCost::default(),
                resource_cost: None,
                splash: None,
                scatter: None,
                pattern: None,
                pitch: None,
                speed: None,
                streak: None,
                pre_attack: None,
                aim_deg: None,
                assist: None,
                suicide: None,
            }
        }
    }

    impl Combat {
        /// Adds `weapon` to the match's action book and its weapon book, and its streak's
        /// modifiers to the book of the streaks' modifiers.
        pub fn add_weapon(world: &mut World, weapon: TestWeapon) -> ActionId {
            let action = TestAction {
                min_range: weapon.min_range,
                clear_line: weapon.clear_line,
                cost: weapon.cost,
                resource_cost: weapon.resource_cost,
                ..TestAction::new(
                    ActionKind::Attack,
                    Aim::Unit {
                        filters: weapon.aim,
                        trips: false,
                    },
                    weapon.range,
                    weapon.windup,
                )
            };
            let action = match weapon.projectile {
                Some(projectile) => action.homing(projectile),
                None => action,
            };
            let id = Actions::add(world, "weapon", action);
            if let Some(bonus) = weapon.range_bonus {
                ById::<ActionId, RangeBonus>::amend(world, |_, book| book.set(id, bonus));
            }
            let scatter = weapon.scatter.map(|radius| Scatter {
                radius,
                tags: Box::new([]),
            });
            let pattern = weapon.pattern.map(|offsets| Pattern { offsets });
            let delivery = match (weapon.projectile, weapon.speed) {
                (Some(_), None) => WeaponDelivery::Projectile { pattern },
                (Some(_), Some(_)) => panic!("a test's weapon of a projectile has no speed"),
                (None, speed) => {
                    assert!(pattern.is_none(), "a test's pattern is a projectile's");
                    speed.map_or(WeaponDelivery::AtOnce, WeaponDelivery::Slow)
                }
            };
            ById::<ActionId, Weapon>::amend(world, |_, book| {
                book.set(
                    id,
                    Weapon {
                        rate: weapon.rate,
                        damage: weapon.damage,
                        kind: weapon.kind,
                        death: DeathKind::FIRST,
                        delivery,
                        scatter,
                        splash: weapon.splash,
                        prefers: weapon.prefers,
                        clip: weapon.clip.map(|clip| PerRank::of([clip])),
                        pitch: weapon.pitch,
                        streak: weapon.streak,
                        pre_attack: weapon.pre_attack,
                        aim: weapon.aim_deg,
                        assist: weapon.assist,
                        suicide: weapon.suicide,
                        ends: false,
                    },
                );
            });
            id
        }

        /// Gives a match with no mode the stat book a weapon reads, its rate, then its damage.
        pub fn load_weapon_stats(world: &mut World) {
            let rules = ["attack_rate", "damage"]
                .map(|name| (Stat::named(name).unwrap(), StatRule::default()));
            Stats::load_rules(world, &BTreeMap::from(rules));
        }
    }
}

#[cfg(test)]
mod tests;
