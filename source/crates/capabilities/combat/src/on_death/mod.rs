use std::num::NonZeroU64;

use campfire_common::Ticks;
use campfire_declarations::{BookCx, BookError, ById, ByIdBuilder, PerId};
use campfire_math::{Num, Rng, Rounding};
use campfire_names::Filter;
use campfire_sim::{MatchRate, SimTick};
use campfire_stats::{LifePool, TypePoolsData, UnitStartError};
use campfire_units::{PoolId, UnitTypes};
use campfire_values::{Bits256, DeathKind, NameId, Named, TagSet, UnitType, UnknownName};

use crate::combat_data::CombatData;
use crate::death_way_data::DeathWayData;
use crate::death_way_id::DeathWayId;
use crate::error::DeathError;
use crate::on_death_data::OnDeathData;

/// What becomes of a unit of a type when it dies, its `on_death` with its names resolved: it
/// stays, despawns, or takes one of its ways (04-capabilities/combat.md, A death takes a way of
/// its type). A fact of the type, which a unit's death reads through its type, as its armor is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OnDeath {
    Stay,
    Despawn,
    Ways(Box<[DeathWay]>),
}

/// A way of a type's death, its kinds a set by index and its test resolved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeathWay {
    deaths: Bits256,
    when: Option<Filter>,
    weight: u32,
    overkill_percent: Num,
    keep_ms: u32,
    spread_ms: u32,
}

/// What a death is, as a way reads it: its kind, its unit's tags as it died, and its overkill.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FellBy {
    pub(crate) kind: DeathKind,
    pub(crate) tags: TagSet,
    pub(crate) overkill: Num,
}

/// What a death took: its way, none of a type that stays or despawns or of a death no way takes,
/// and the ticks it keeps its unit dead, none for one that stays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DeathTaken {
    pub(crate) way: Option<WayDrawn>,
    pub(crate) kept: Option<Ticks>,
}

/// A way a death drew, and the ticks after the death its middle plays at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct WayDrawn {
    pub(crate) id: DeathWayId,
    pub(crate) middle: Ticks,
}

impl PerId<UnitType> for OnDeath {
    const SCRIPTS_ONLY: bool = false;
}

impl OnDeath {
    /// The most ways a type's death lists, as a way's id counts them.
    pub const MOST_WAYS: usize = 1 << u8::BITS;

    /// The least and the most percent of a way's keep its middle falls at, as
    /// `SlowDeathBehavior::beginSlowDeath` draws its midpoint frame.
    const MIDDLE_LEAST: u64 = 35;
    const MIDDLE_MOST: u64 = 65;

    /// What each unit type with a `combat` section and the life pool does at its death, a
    /// projectile type's among them (04-capabilities/actions.md, A projectile type may have life),
    /// an avatar staying; an error for a type with `combat` of more than pulses and not the life
    /// pool, or the life pool and not `combat`: a unit that can die is one that combat kills, and
    /// one of no life may pulse alone (04-capabilities/combat.md, A type of no life may pulse); for
    /// a way's death kind the mode does not name or tag the mode lacks, and for more ways than
    /// `MOST_WAYS`.
    pub fn book(cx: &BookCx<'_>) -> Result<ById<UnitType, Self>, BookError> {
        let life = cx.fact_if::<LifePool>()?.and_then(|life| life.0);
        let pools = cx.names_if::<PoolId>()?;
        let kinds = cx.names_if::<DeathKind>()?;
        let tags = cx.fact::<UnitTypes>()?.tags();
        let mut book = ByIdBuilder::default();
        for unit in cx.types() {
            let lives = (unit.data.section::<TypePoolsData>()).is_some_and(|held| {
                held.0.iter().any(|name| {
                    let pool = pools.and_then(|pools| pools.named(name.as_str()));
                    pool.is_some() && pool == life
                })
            });
            let fail = |error| unit.at().rule(error);
            let on_death = match (unit.data.section::<CombatData>(), lives) {
                (Some(_), true) if unit.is_avatar() => &OnDeathData::Stay,
                (Some(combat), true) => &combat.on_death,
                (Some(combat), false) if combat.pulses_alone() => continue,
                (Some(_), false) => return Err(fail(UnitStartError::NoLifePool)),
                (None, true) => return Err(fail(UnitStartError::NoCombat)),
                (None, false) => continue,
            };
            let death = match on_death {
                OnDeathData::Stay => Self::Stay,
                OnDeathData::Despawn => Self::Despawn,
                OnDeathData::Ways(ways) => {
                    if ways.len() > Self::MOST_WAYS {
                        return Err(unit.at().rule(DeathError::TooManyWays));
                    }
                    let unknown = |unknown| unit.at().unknown(unknown);
                    let way = |data: &DeathWayData| {
                        let mut deaths = if data.deaths.is_empty() {
                            Bits256::ALL
                        } else {
                            Bits256::NONE
                        };
                        for name in &data.deaths {
                            let kind = kinds.and_then(|kinds| kinds.named(name.as_str()));
                            let kind = kind
                                .ok_or_else(|| unknown(UnknownName::new(DeathKind::NAMES, name)))?;
                            deaths = deaths.with(kind.index());
                        }
                        let when = data
                            .when
                            .as_ref()
                            .map(|when| Filter::resolve(when.filter(), tags));
                        Ok(DeathWay {
                            deaths,
                            when: when.transpose().map_err(unknown)?,
                            weight: data.weight.get(),
                            overkill_percent: data.overkill_percent,
                            keep_ms: data.keep_ms,
                            spread_ms: data.spread_ms,
                        })
                    };
                    let ways = ways.iter().map(way);
                    Self::Ways(ways.collect::<Result<_, BookError>>()?)
                }
            };
            book.set(unit.unit_type, death);
        }
        Ok(book.build())
    }

    /// What a death of `fell` takes at `rate`: of its ways that take it, one drawn by its weight,
    /// as `SlowDeathBehavior::onDie` draws one, kept for its time and a draw of its spread in
    /// whole ticks, `SimTick::FRAME_MOST` at the least, so the send of the frame that ran the death
    /// holds it (04-capabilities/combat.md, A death replicates before its unit goes), its middle a
    /// draw of whole ticks between 35 % and 65 % of its time and spread, as `beginSlowDeath` draws
    /// its midpoint; a death no way takes despawns, as an object no slow death applies to goes.
    /// `draws` opens the unit's sequence, only for a death a way takes.
    pub(crate) fn take(
        &self,
        fell: FellBy,
        rate: MatchRate,
        draws: impl FnOnce() -> Rng,
    ) -> DeathTaken {
        let despawn = DeathTaken {
            way: None,
            kept: Some(SimTick::FRAME_MOST),
        };
        let ways = match self {
            Self::Stay => {
                return DeathTaken {
                    way: None,
                    kept: None,
                };
            }
            Self::Despawn => return despawn,
            Self::Ways(ways) => ways,
        };
        let total = ways
            .iter()
            .map(|way| u64::from(way.weight(fell)))
            .sum::<u64>();
        let Some(total) = NonZeroU64::new(total) else {
            return despawn;
        };
        let mut rng = draws();
        let at = Self::way_at(ways, fell, rng.below(total));
        let way = &ways[at];
        let ticks = |ms: u32| {
            rate.ticks(u64::from(ms))
                .expect("a u32 of milliseconds at a u32 rate counts in a u64 of ticks")
        };
        let spread = NonZeroU64::new(ticks(way.spread_ms).get() + 1).expect("a count and one");
        let kept = ticks(way.keep_ms).get() + rng.below(spread);
        let [least, most] = [Self::MIDDLE_LEAST, Self::MIDDLE_MOST].map(|share| kept * share / 100);
        let middle = least + rng.below(NonZeroU64::new(most - least + 1).expect("a count and one"));
        DeathTaken {
            way: Some(WayDrawn {
                id: DeathWayId::new(at),
                middle: Ticks::new(middle),
            }),
            kept: Some(Ticks::new(kept).max(SimTick::FRAME_MOST)),
        }
    }

    /// The place in `ways` of the way `roll`, below their weights' total for `fell`, falls in, as
    /// `onDie` takes the first whose weight its roll is within.
    fn way_at(ways: &[DeathWay], fell: FellBy, roll: u64) -> usize {
        let mut left = roll;
        let at = ways.iter().position(|way| {
            let weight = u64::from(way.weight(fell));
            let within = left < weight;
            left -= weight.min(left);
            within
        });
        at.expect("a roll below the total falls in a way's weight")
    }

    /// How many ways it lists, none for a type that stays or despawns.
    pub fn ways(&self) -> usize {
        match self {
            Self::Stay | Self::Despawn => 0,
            Self::Ways(ways) => ways.len(),
        }
    }
}

impl DeathWay {
    /// Its weight for a death of `fell`: 0 for a death it does not take; else its weight and its
    /// overkill's percent of the death's, truncated toward 0, at least 1, as
    /// `getProbabilityModifier` weighs a slow death.
    fn weight(&self, fell: FellBy) -> u32 {
        let takes = self.deaths.contains(fell.kind.index())
            && self
                .when
                .as_ref()
                .is_none_or(|when| when.selects_tags(fell.tags));
        if !takes {
            return 0;
        }
        let hundredths = self
            .overkill_percent
            .saturating_mul(fell.overkill, Rounding::NearestEven);
        // Toward 0, as the game's cast to `Int` truncates, and exact, as the integers' division
        // is: a percent of 20 adds 1 at an overkill of 5 whole lives.
        let added = hundredths.to_bits() / Num::int(100).to_bits();
        let weight = i64::from(self.weight).saturating_add(added).max(1);
        u32::try_from(weight).unwrap_or(u32::MAX)
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use campfire_math::Num;
    use campfire_values::Bits256;

    use crate::on_death::{DeathWay, OnDeath};

    impl OnDeath {
        /// The death of one way, of every kind, unit and overkill, of weight 1, that keeps its
        /// unit `keep_ms`.
        pub fn kept(keep_ms: u32) -> Self {
            Self::Ways(Box::new([DeathWay {
                deaths: Bits256::ALL,
                when: None,
                weight: 1,
                overkill_percent: Num::ZERO,
                keep_ms,
                spread_ms: 0,
            }]))
        }
    }
}

#[cfg(test)]
mod tests;
