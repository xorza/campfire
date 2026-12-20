use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU32;

use campfire_common::{DeclaredName, Ticks};
use campfire_math::Num;
use campfire_script::{DataSection, DataTable, StateDecl};
use campfire_sim::MatchRate;
use campfire_values::{FilterData, Number, PackagePath, Param, Stat};
use serde::{Deserialize, Serialize};

use crate::error::ModifierProblem;
use crate::interval_revival::IntervalRevival;
use crate::stat_change::StatChange;

/// A modifier as its data file declares it, in milliseconds.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModifierData {
    pub script: Option<PackagePath>,
    /// Absent: until removed.
    pub duration_ms: Option<Number>,
    pub interval_ms: Option<Number>,
    /// What its interval does as its carrier comes back to life.
    #[serde(default)]
    pub interval_revival: IntervalRevival,
    /// The action of its package, of the `interval` kind, its source runs at its carrier each
    /// interval, before its hook.
    pub interval_action: Option<DeclaredName>,
    /// The action of its package, of the `start` kind, its source, or its carrier for an
    /// instance of no source, runs at its carrier as an instance of it starts.
    pub start_action: Option<DeclaredName>,
    /// The action of its package, of the `start` kind, its source, or its carrier for an
    /// instance of no source, runs at its carrier as an instance of it runs out its time.
    pub expire_action: Option<DeclaredName>,
    pub stacks_expire_ms: Option<Number>,
    #[serde(default)]
    pub reapply: Reapply,
    /// How many sources' holds a carrier keeps at once.
    #[serde(default)]
    pub held_sources: HeldSources,
    /// Absent: no limit.
    pub max_stacks: Option<NonZeroU32>,
    /// Per stack.
    #[serde(default)]
    pub stats: BTreeMap<Stat, StatChange>,
    /// The tags it grants its carrier.
    #[serde(default)]
    pub tags: Vec<DeclaredName>,
    /// The modifier ends when the shield is spent.
    pub shield: Option<Number>,
    pub aura: Option<AuraData>,
    /// The units of its player a player modifier holds on; absent, all of them.
    pub affects: Option<FilterData>,
    /// The player modifier of its package its carrier's player holds while a living carrier of
    /// the player holds it.
    pub player: Option<DeclaredName>,
    #[serde(default)]
    pub params: BTreeMap<DeclaredName, Param>,
    /// The params its stat changes read that each call that applies it gives, by the names it
    /// reads them (04-capabilities/stats.md, A call may give a modifier's params).
    #[serde(default)]
    pub given: BTreeSet<DeclaredName>,
    #[serde(default)]
    pub state: BTreeMap<DeclaredName, StateDecl>,
}

impl ModifierData {
    /// Its aura radius's and its shield's signs: `Negative` for one below zero, as a value, or
    /// at a rank of its own param, or, for a param it does not declare, of that param of one of
    /// `appliers`, the params of the actions that apply it.
    pub fn check_signs<'a>(
        &self,
        appliers: impl IntoIterator<Item = &'a BTreeMap<DeclaredName, Param>> + Clone,
    ) -> Result<(), ModifierProblem> {
        let negative = |value: Option<Num>| value.is_some_and(|value| value < Num::ZERO);
        let numbers = [
            self.aura.as_ref().map(|aura| &aura.radius),
            self.shield.as_ref(),
        ];
        let below = numbers.into_iter().flatten().any(|number| match number {
            Number::Value(value) => negative(value.to_num()),
            Number::Param(reference) => match self.params.get(&reference.param) {
                Some(param) => param.numbers().any(negative),
                None => appliers
                    .clone()
                    .into_iter()
                    .filter_map(|params| params.get(&reference.param))
                    .any(|param| param.numbers().any(negative)),
            },
        });
        if below {
            return Err(ModifierProblem::Negative);
        }
        Ok(())
    }

    /// `ms` milliseconds of one of its times, up to the next whole one, in ticks at `rate`;
    /// `None` for a negative time or one too large to count.
    pub fn ticks(ms: Num, rate: MatchRate) -> Option<Ticks> {
        let ms = u64::try_from(ms.ceil()).ok()?;
        rate.duration(ms)
    }

    /// Its times, as its data gives them: its duration, its interval and its stacks' expiry.
    pub fn times(&self) -> impl Iterator<Item = &Number> {
        [
            self.duration_ms.as_ref(),
            self.interval_ms.as_ref(),
            self.stacks_expire_ms.as_ref(),
        ]
        .into_iter()
        .flatten()
    }

    /// Every number field that reads a param, `{ param = "<name>" }`: the names it reads.
    pub fn param_refs(&self) -> impl Iterator<Item = &DeclaredName> + '_ {
        [
            self.duration_ms.as_ref(),
            self.interval_ms.as_ref(),
            self.stacks_expire_ms.as_ref(),
            self.shield.as_ref(),
            self.aura.as_ref().map(|aura| &aura.radius),
        ]
        .into_iter()
        .flatten()
        .chain(self.stats.values().map(|change| &change.value))
        .filter_map(Number::param)
    }
}

/// How many sources a carrier holds a modifier from at once by holds, as auras and containers hold
/// it and the givers of a player modifier give it: each one's instance, or the lowest source's
/// alone, as Zero Hour's propaganda towers each heal a unit only from its one benefactor
/// (`attemptHealingFromSoleBenefactor`), its player counts a plan once, and a Dota aura of one name
/// does not stack (04-capabilities/stats.md, A held modifier may hold from one source;
/// 04-capabilities/stats.md, A player's given modifier comes from each carrier).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HeldSources {
    #[default]
    Each,
    One,
}

/// What a second application of a modifier from the same source does.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reapply {
    #[default]
    Refresh,
    Stack,
    Ignore,
}

impl Reapply {
    /// The stacks of an instance of `stacks` after one more application from its source, up to
    /// `max_stacks`.
    pub(crate) const fn stacks(self, stacks: u32, max_stacks: Option<NonZeroU32>) -> u32 {
        match (self, max_stacks) {
            (Self::Stack, Some(max)) if stacks >= max.get() => stacks,
            (Self::Stack, _) => stacks.saturating_add(1),
            (Self::Refresh | Self::Ignore, _) => stacks,
        }
    }
}

/// A modifier held on the units within `radius` that `affects` selects, its source among them
/// unless `spares_source`, as a splash spares it (04-capabilities/stats.md, An aura may spare its
/// source).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AuraData {
    pub radius: Number,
    pub affects: FilterData,
    #[serde(default)]
    pub spares_source: bool,
    pub modifier: DeclaredName,
}

impl DataSection for ModifierData {
    const TABLE: DataTable = DataTable::new("A modifier, `[modifiers.<id>]`");
}

impl DataSection for AuraData {
    const TABLE: DataTable = DataTable::new("A modifier's `aura`");
}

#[cfg(test)]
mod tests {
    use campfire_codec::Toml;

    use super::*;

    #[test]
    fn a_modifiers_default_is_what_an_empty_table_reads() {
        assert_eq!(Toml::parse::<ModifierData>(""), Ok(ModifierData::default()));
    }
}
