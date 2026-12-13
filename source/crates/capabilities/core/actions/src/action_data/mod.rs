use std::any::Any;
use std::collections::BTreeMap;
use std::num::NonZeroU8;
use std::slice;
use std::sync::Arc;

use campfire_codec::{StructFields, TomlError, TomlTable, TomlValue};
use campfire_common::{DeclaredName, Ticks};
use campfire_declarations::SectionReaders;
use campfire_math::{Distance, Num};
use campfire_players::ResourceAmount;
use campfire_script::DataTable;
use campfire_sim::MatchRate;
use campfire_units::PoolCost;
use campfire_values::{FilterData, Number, Param, Rank, Ranked, Scalar, TimeTooLarge};
use serde::de::Error;

use crate::action_keys::{ActionKeys, SecondCost, Toggle};
use crate::action_kind::ActionKind;
use crate::action_range::ActionRange;
use crate::cooldown_holder::CooldownHolder;
use crate::cost_target::CostTarget;
use crate::delivery_section::{DeliverySection, DeliverySections};
use crate::error::{ActionField, ActionProblem};
use crate::kind_section::{KindSection, KindSections};
use crate::kind_takes::Takes;
use crate::list_hook::ListHook;
use crate::listed_effect::effect_data::EffectData;
use crate::listed_effect::error::EffectRule;
use crate::pipeline_field::PipelineField;
use crate::range_field::RangeField;
use crate::rank_toggle::{DrainRate, PoolDrain, RankToggle, ToggleDrain};
use crate::rank_values::{ChannelRule, ChargeRule, CostRun, LoadedRanks, RankValues};
use crate::targeting::Targeting;

/// An action as its package's `[actions.<id>]` declares it, in milliseconds: the pipeline's
/// keys, each capability field one value or one per rank, its delivery, its kind's section, which
/// reads the rest of its table (04-capabilities/actions.md, Each kind owns its section), and its
/// effect lists.
#[derive(Debug, Clone)]
pub struct ActionData {
    pub keys: ActionKeys,
    /// How it reaches what it affects, other than at once, as the module that registers the
    /// delivery's form reads it.
    pub delivery: Option<Arc<dyn DeliverySection>>,
    /// Its kind, and the fields of its kind's own, as the module that registers its kind reads
    /// them.
    pub section: Arc<dyn KindSection>,
    /// The effects of its resolve, which queue before its script's `on_resolve`.
    pub on_resolve: Vec<EffectData>,
    /// The effects of each hit of its delivery, which queue before `on_hit`.
    pub on_hit: Vec<EffectData>,
    /// The effects of its delivery's end, which queue before `on_end`.
    pub on_end: Vec<EffectData>,
    /// The effects of each tick of its channel, which queue before `on_channel_tick`
    /// (04-capabilities/actions.md, A channel's tick has its list).
    pub on_channel_tick: Vec<EffectData>,
}

// By hand, as a derive compares the trait objects by a move.
impl PartialEq for ActionData {
    fn eq(&self, other: &Self) -> bool {
        let Self {
            keys,
            delivery,
            section,
            on_resolve,
            on_hit,
            on_end,
            on_channel_tick,
        } = self;
        *keys == other.keys
            && *delivery == other.delivery
            && **section == *other.section
            && *on_resolve == other.on_resolve
            && *on_hit == other.on_hit
            && *on_end == other.on_end
            && *on_channel_tick == other.on_channel_tick
    }
}

impl Eq for ActionData {}

impl ActionData {
    /// The table of an action's fields, which the pipeline and each kind's module give.
    pub const TABLE: DataTable = DataTable::new("An action, `[actions.<id>]`");

    /// The length of every per-rank array it holds: its capability fields' and its params'.
    pub fn rank_counts(&self) -> impl Iterator<Item = usize> + '_ {
        let range = self.keys.range.as_ref().and_then(Ranked::ranks);
        let numbers = self.ranked_numbers().chain(self.costs());
        let numbers = numbers.chain(self.section.numbers()).map(Ranked::ranks);
        let params = self.keys.params.values().map(Param::ranks);
        [range].into_iter().chain(numbers).chain(params).flatten()
    }

    /// Each of the pipeline's fields it gives that is a number at each rank, which may read a
    /// param: its minimum range, clear line, cooldown, windup, channel, charges and charge.
    fn ranked_numbers(&self) -> impl Iterator<Item = &Ranked<Number>> {
        [
            self.keys.min_range.as_ref(),
            self.keys.clear_line.as_ref(),
            self.keys.cooldown_ms.as_ref(),
            self.keys.windup_ms.as_ref(),
            self.keys
                .channel
                .as_ref()
                .and_then(|channel| channel.duration_ms.as_ref()),
            self.keys.channel.as_ref().map(|channel| &channel.tick_ms),
            self.keys
                .channel
                .as_ref()
                .and_then(|channel| channel.windup_spread.as_ref()),
            self.keys
                .channel
                .as_ref()
                .and_then(|channel| channel.wind_down_ms.as_ref()),
            self.keys.charges.as_ref().map(|charges| &charges.max),
            self.keys
                .charges
                .as_ref()
                .map(|charges| &charges.recharge_ms),
            self.keys.charging.as_ref().map(|charge| &charge.max_ms),
        ]
        .into_iter()
        .flatten()
    }

    /// Every pool or player resource it costs something in, its toggle's among them.
    pub fn cost_names(&self) -> impl Iterator<Item = &DeclaredName> + '_ {
        let attack = self.attack_cost().into_iter().flat_map(BTreeMap::keys);
        let second = self.second_cost().into_iter().flat_map(BTreeMap::keys);
        self.keys.cost.keys().chain(attack).chain(second)
    }

    /// Each number of its cost and its toggle's, in its pools: amounts, shares and the shares
    /// below which a pool turns its toggle off.
    fn costs(&self) -> impl Iterator<Item = &Ranked<Number>> + '_ {
        let attack = self.attack_cost().into_iter().flat_map(BTreeMap::values);
        let second = self.second_cost().into_iter().flat_map(BTreeMap::values);
        let second = second.flat_map(SecondCost::numbers);
        self.keys.cost.values().chain(attack).chain(second)
    }

    /// Its toggle's cost as each attack goes off, when it pays so.
    const fn attack_cost(&self) -> Option<&BTreeMap<DeclaredName, Ranked<Number>>> {
        match &self.keys.toggle {
            Some(Toggle::CostPerAttack(cost)) => Some(cost),
            _ => None,
        }
    }

    /// Its toggle's cost of each second, when it drains so.
    const fn second_cost(&self) -> Option<&BTreeMap<DeclaredName, SecondCost>> {
        match &self.keys.toggle {
            Some(Toggle::CostPerSecond(cost)) => Some(cost),
            _ => None,
        }
    }

    /// The rule `number`, a number of one of its effects, breaks: a value at some rank, its own or
    /// its param's, past what a sim number holds, or below 0. A param it does not declare gives
    /// none, which its effects' names refuse.
    pub(crate) fn number_rule(&self, number: &Number) -> Result<(), EffectRule> {
        let (value, param) = match number {
            Number::Value(value) => (Some(value.to_num()), None),
            Number::Param(reference) => (None, self.keys.params.get(&reference.param)),
        };
        let values = value
            .into_iter()
            .chain(param.into_iter().flat_map(Param::numbers));
        for value in values {
            if value.ok_or(EffectRule::Overflow)? < Num::ZERO {
                return Err(EffectRule::Negative);
            }
        }
        Ok(())
    }

    /// Whether `number`, a duration or a count of one of its effects, is whole within a `u32` at
    /// every rank, and reads no scaling param, whose value only a call knows.
    pub(crate) fn is_whole(&self, number: &Number) -> bool {
        let values = match number {
            Number::Value(value) => slice::from_ref(value),
            Number::Param(reference) => match self.keys.params.get(&reference.param) {
                Some(Param::Ranked(ranked)) => ranked.values(),
                Some(Param::Scaling(_)) => return false,
                None => &[],
            },
        };
        let whole =
            |value: &Scalar| matches!(value, Scalar::Int(int) if u32::try_from(*int).is_ok());
        values.iter().all(whole)
    }

    /// Whether every per-rank array it holds has an entry for each of `ranks` ranks.
    pub fn check_ranks(&self, ranks: usize) -> bool {
        self.rank_counts().all(|count| count == ranks)
    }

    /// Its fields at each of its `ranks` ranks, times in ticks at `rate`, what its cost's names
    /// take from by `target`; an error for a per-rank array of another length, a
    /// field that does not hold at a rank, a use's, a build's or a gather's range that is global
    /// at a rank, a minimum range not within a range of meters at a rank, or a time that does not
    /// count in ticks.
    pub(crate) fn load_ranks(
        &self,
        ranks: u8,
        rate: MatchRate,
        target: impl Fn(&DeclaredName) -> Option<CostTarget>,
    ) -> Result<LoadedRanks, ActionProblem> {
        if !self.check_ranks(usize::from(ranks)) {
            return Err(ActionProblem::RankCount(ranks));
        }
        let metered = self.section.takes().metered();
        let mut loaded = LoadedRanks {
            values: Vec::with_capacity(usize::from(ranks)),
            resource_costs: Vec::new(),
        };
        for rank in (1..=ranks).filter_map(Rank::new) {
            let values = self.rank_values(rank, rate, &target, &mut loaded.resource_costs)?;
            if metered && values.range == ActionRange::Global {
                return Err(ActionProblem::Global);
            }
            let within = |min: Distance| match values.range {
                ActionRange::Meters(range) => min < range,
                ActionRange::Global => false,
            };
            if values.min_range.is_some_and(|min| !within(min)) {
                return Err(ActionProblem::MinRange);
            }
            loaded.values.push(values);
        }
        Ok(loaded)
    }

    /// Its capability fields at `rank`, a `{ param }` read from its params at that rank, what
    /// each name of its cost takes from by `target`, times in ticks at `rate`: global reach and 0
    /// for a field it lacks; its costs in player resources pushed onto `resource_costs`, whose
    /// run it holds. A field must be a whole number of milliseconds that counts in ticks, of a
    /// pool or of a player resource that `target` finds, or a range of meters that is not
    /// negative; and it may not read a scaling param, whose value is the caster's, not the
    /// action's.
    pub(crate) fn rank_values(
        &self,
        rank: Rank,
        rate: MatchRate,
        target: impl Fn(&DeclaredName) -> Option<CostTarget>,
        resource_costs: &mut Vec<ResourceAmount>,
    ) -> Result<RankValues, ActionProblem> {
        let whole = |field, ranked: Option<&Ranked<Number>>| self.whole(rank, field, ranked);
        let ticks = |field, ranked: Option<&Ranked<Number>>| {
            Ok::<_, ActionProblem>(rate.ticks(whole(field, ranked)?).ok_or(TimeTooLarge)?)
        };
        let range = match &self.keys.range {
            None => ActionRange::Global,
            Some(ranked) => match ranked.get(rank).ok_or(ActionField::Range)? {
                RangeField::Range(range) => *range,
                RangeField::Param(reference) => {
                    let meters = self.param_at(rank, reference.param.as_str());
                    let meters = meters.ok_or(ActionField::Range)?.to_num();
                    let meters = meters.and_then(Distance::new);
                    ActionRange::Meters(meters.ok_or(ActionField::Range)?)
                }
            },
        };
        let mut cost = Vec::with_capacity(self.keys.cost.len());
        let start = resource_costs.len();
        for (name, amount) in &self.keys.cost {
            let amount = whole(ActionField::Cost, Some(amount))?;
            let amount = i64::try_from(amount).ok().ok_or(ActionField::Cost)?;
            match target(name).ok_or(ActionField::Cost)? {
                CostTarget::Pool(pool) => {
                    cost.push((pool, Num::from_int(amount).ok_or(ActionField::Cost)?));
                }
                CostTarget::Resource(resource) => {
                    resource_costs.push(ResourceAmount { resource, amount });
                }
            }
        }
        let meters = |field, ranked: Option<&Ranked<Number>>| {
            ranked
                .map(|ranked| {
                    let meters = self.value_at(rank, ranked).and_then(Scalar::to_num);
                    meters.and_then(Distance::new).ok_or(field)
                })
                .transpose()
        };
        Ok(RankValues {
            range,
            min_range: meters(ActionField::MinRange, self.keys.min_range.as_ref())?,
            clear_line: meters(ActionField::ClearLine, self.keys.clear_line.as_ref())?,
            cooldown: ticks(ActionField::Cooldown, self.keys.cooldown_ms.as_ref())?,
            cost: PoolCost::new(cost),
            windup: ticks(ActionField::Windup, self.keys.windup_ms.as_ref())?,
            charges: self.charges_at(rank, rate)?,
            toggle: self.toggle_at(rank, &target)?,
            channel: self.channel_at(rank, rate)?,
            charge: self.charge_at(rank, rate)?,
            resource_cost: CostRun::new(start, resource_costs.len()),
        })
    }

    /// The value `ranked` gives at `rank`, a `{ param }` read from its params at that rank; none
    /// for a rank it lacks, or a param it does not declare or that scales, whose value is the
    /// caster's, not the action's. A kind's section reads its own numbers by it.
    pub fn value_at(&self, rank: Rank, ranked: &Ranked<Number>) -> Option<Scalar> {
        match ranked.get(rank)? {
            Number::Value(value) => Some(*value),
            Number::Param(reference) => self.param_at(rank, reference.param.as_str()),
        }
    }

    /// The whole number at least 0 that `ranked` gives at `rank`, as `value_at` reads it; none
    /// for another value.
    pub fn whole_at(&self, rank: Rank, ranked: &Ranked<Number>) -> Option<u64> {
        match self.value_at(rank, ranked)? {
            Scalar::Int(value) => u64::try_from(value).ok(),
            Scalar::Decimal(_) => None,
        }
    }

    /// Its param `name` at `rank`, a ranked one; none for one it does not declare, or a scaling
    /// one.
    fn param_at(&self, rank: Rank, name: &str) -> Option<Scalar> {
        match self.keys.params.get(name) {
            Some(Param::Ranked(ranked)) => ranked.get(rank).copied(),
            Some(Param::Scaling(_)) | None => None,
        }
    }

    /// The whole number `ranked` gives at `rank`, as `whole_at` reads it; 0 with none, and
    /// `field` for one that is not a whole number at least 0.
    fn whole(
        &self,
        rank: Rank,
        field: ActionField,
        ranked: Option<&Ranked<Number>>,
    ) -> Result<u64, ActionField> {
        ranked.map_or(Ok(0), |ranked| self.whole_at(rank, ranked).ok_or(field))
    }

    /// Its charges at `rank`: a count of 1 to 255, and a recharge.
    fn charges_at(&self, rank: Rank, rate: MatchRate) -> Result<Option<ChargeRule>, ActionProblem> {
        let field = ActionField::Charges;
        self.keys
            .charges
            .as_ref()
            .map(|charges| {
                let max = self.whole(rank, field, Some(&charges.max))?;
                let max = u8::try_from(max).ok().and_then(NonZeroU8::new);
                let recharge = self.whole(rank, field, Some(&charges.recharge_ms))?;
                Ok(ChargeRule {
                    max: max.ok_or(field)?,
                    recharge: rate.ticks(recharge).ok_or(TimeTooLarge)?,
                })
            })
            .transpose()
    }

    /// Its toggle at `rank`: its cost, in the pools `target` finds alone, an amount a whole
    /// number and a share any number not negative.
    fn toggle_at(
        &self,
        rank: Rank,
        target: impl Fn(&DeclaredName) -> Option<CostTarget>,
    ) -> Result<Option<RankToggle>, ActionField> {
        let field = ActionField::Toggle;
        let pool = |name: &DeclaredName| match target(name) {
            Some(CostTarget::Pool(pool)) => Ok(pool),
            _ => Err(field),
        };
        let whole = |amount: &Ranked<Number>| {
            let amount = self.whole(rank, field, Some(amount))?;
            i64::try_from(amount)
                .ok()
                .and_then(Num::from_int)
                .ok_or(field)
        };
        let share = |share: &Ranked<Number>| {
            let share = self.value_at(rank, share).and_then(Scalar::to_num);
            share.filter(|&share| share >= Num::ZERO).ok_or(field)
        };
        let Some(toggle) = &self.keys.toggle else {
            return Ok(None);
        };
        Ok(Some(match toggle {
            Toggle::CostPerAttack(costs) => {
                let mut cost = Vec::with_capacity(costs.len());
                for (name, amount) in costs {
                    cost.push((pool(name)?, whole(amount)?));
                }
                RankToggle::Attack(PoolCost::new(cost))
            }
            Toggle::CostPerSecond(costs) => {
                let mut drains = Vec::with_capacity(costs.len());
                for (name, cost) in costs {
                    let drain = match cost {
                        SecondCost::Amount(amount) => PoolDrain {
                            per_second: DrainRate::Amount(whole(amount)?),
                            off_below: None,
                        },
                        SecondCost::Share(cost) => PoolDrain {
                            per_second: DrainRate::Share(share(&cost.share)?),
                            off_below: cost.off_below.as_ref().map(share).transpose()?,
                        },
                    };
                    drains.push((pool(name)?, drain));
                }
                RankToggle::Second(ToggleDrain::new(drains))
            }
        }))
    }

    /// Its charge's most at `rank`: whole milliseconds, not 0.
    fn charge_at(&self, rank: Rank, rate: MatchRate) -> Result<Option<Ticks>, ActionProblem> {
        let field = ActionField::Charge;
        self.keys
            .charging
            .as_ref()
            .map(|charge| {
                let most = self.whole(rank, field, Some(&charge.max_ms))?;
                let most = (most > 0).then_some(most).ok_or(field)?;
                Ok(rate.ticks(most).ok_or(TimeTooLarge)?)
            })
            .transpose()
    }

    /// Its channel at `rank`: a length, when it has one, a time between ticks and a wind-down,
    /// when it has one, none of them 0, a windup spread of 0 to below 1, and whether damage cuts
    /// it.
    fn channel_at(
        &self,
        rank: Rank,
        rate: MatchRate,
    ) -> Result<Option<ChannelRule>, ActionProblem> {
        let field = ActionField::Channel;
        self.keys
            .channel
            .as_ref()
            .map(|channel| {
                let ticks = |ranked: &Ranked<Number>| {
                    let ms = self.whole(rank, field, Some(ranked))?;
                    let ms = (ms > 0).then_some(ms).ok_or(field)?;
                    Ok::<_, ActionProblem>(rate.ticks(ms).ok_or(TimeTooLarge)?)
                };
                let spread = channel.windup_spread.as_ref().map(|ranked| {
                    let spread = self.value_at(rank, ranked).and_then(Scalar::to_num);
                    spread
                        .filter(|spread| (Num::ZERO..Num::ONE).contains(spread))
                        .ok_or(field)
                });
                Ok(ChannelRule {
                    duration: channel.duration_ms.as_ref().map(ticks).transpose()?,
                    tick: ticks(&channel.tick_ms)?,
                    damage_interrupts: channel.damage_interrupts,
                    windup_spread: spread.transpose()?,
                    wind_down: channel.wind_down_ms.as_ref().map(ticks).transpose()?,
                })
            })
            .transpose()
    }

    /// Every number field that reads a param, `{ param = "<name>" }`: the names it reads.
    pub fn param_refs(&self) -> impl Iterator<Item = &DeclaredName> + '_ {
        self.ranked_numbers()
            .chain(self.costs())
            .chain(self.section.numbers())
            .flat_map(Ranked::values)
            .filter_map(Number::param)
            .chain(self.keys.range.iter().flat_map(Ranked::values).filter_map(
                |range| match range {
                    RangeField::Range(_) => None,
                    RangeField::Param(reference) => Some(&reference.param),
                },
            ))
            .chain(
                self.effects()
                    .flat_map(|effect| effect.does.numbers())
                    .filter_map(Number::param),
            )
    }

    /// The ids of the modifiers its data names: the one it holds, its passive, and those its
    /// effect lists apply.
    pub fn modifiers(&self) -> impl Iterator<Item = &DeclaredName> + '_ {
        let effects = self.effects().filter_map(|effect| effect.does.modifier());
        let passive = self.keys.passive.as_ref().map(|passive| &passive.modifier);
        [self.keys.hold.as_ref(), passive]
            .into_iter()
            .flatten()
            .chain(effects)
    }

    /// Its effect lists, each with the hook it runs before: `on_resolve`, `on_hit`, `on_end`,
    /// `on_channel_tick`.
    pub const fn effect_lists(&self) -> [(ListHook, &[EffectData]); 4] {
        [
            (ListHook::OnResolve, self.on_resolve.as_slice()),
            (ListHook::OnHit, self.on_hit.as_slice()),
            (ListHook::OnEnd, self.on_end.as_slice()),
            (ListHook::OnChannelTick, self.on_channel_tick.as_slice()),
        ]
    }

    /// Every effect of its lists, and of the lists an effect holds, however deep.
    pub fn effects(&self) -> impl Iterator<Item = &EffectData> + '_ {
        let mut found = Vec::new();
        let mut open: Vec<&EffectData> = self
            .on_resolve
            .iter()
            .chain(&self.on_hit)
            .chain(&self.on_end)
            .chain(&self.on_channel_tick)
            .collect();
        while let Some(effect) = open.pop() {
            open.extend(effect.does.held());
            found.push(effect);
        }
        found.into_iter()
    }

    /// The action `table` gives: its lists each read with the release's `readers`, the keys of
    /// the pipeline, and the rest of its table as the section of its kind, which the module that
    /// registers the kind reads; an error for a kind no module registers.
    pub(crate) fn read(mut table: TomlTable, readers: &SectionReaders) -> Result<Self, TomlError> {
        let mut list = |key| {
            table
                .take_value(key)
                .map_or(Ok(Vec::new()), |list| EffectData::read_list(list, readers))
        };
        let [on_resolve, on_hit, on_end, on_channel_tick] = ActionKeys::LISTS.map(&mut list);
        let delivery = table.take_value(ActionKeys::DELIVERY);
        let delivery = delivery.map(|delivery| Self::read_delivery(delivery, readers));
        let kind = table
            .take_value(ActionKeys::KIND)
            .map(TomlValue::read)
            .transpose()?;
        let kind: ActionKind = kind.unwrap_or_default();
        let keys = table.take_keys(StructFields::of::<ActionKeys>().iter().copied());
        let keys: ActionKeys = keys.read()?;
        let Some(read) = readers.listed::<KindSections>(kind.name()) else {
            return Err(TomlError::custom(format_args!(
                "the release runs no action of the kind `{}`",
                kind.name()
            )));
        };
        let section = read(TomlValue::from(table), readers)?;
        debug_assert_eq!(
            section.kind(),
            kind,
            "a kind's section is registered by its kind's name"
        );
        Ok(Self {
            keys,
            delivery: delivery.transpose()?,
            section,
            on_resolve: on_resolve?,
            on_hit: on_hit?,
            on_end: on_end?,
            on_channel_tick: on_channel_tick?,
        })
    }

    /// The delivery `value` gives, as the module whose form's key it names reads it: an error for
    /// a delivery that names no form a module registers, or two.
    fn read_delivery(
        value: TomlValue,
        readers: &SectionReaders,
    ) -> Result<Arc<dyn DeliverySection>, TomlError> {
        let table: TomlTable = value.clone().read()?;
        let mut named = readers
            .listed_keys::<DeliverySections>()
            .filter(|key| table.holds(key));
        let (Some(key), None) = (named.next(), named.next()) else {
            let forms: Vec<&str> = readers.listed_keys::<DeliverySections>().collect();
            return Err(TomlError::custom(format_args!(
                "a delivery names one of {}",
                forms.join(", ")
            )));
        };
        let read = readers
            .listed::<DeliverySections>(key)
            .expect("a listed key has its read");
        read(value, readers)
    }

    /// Its delivery, when its form is a `D`.
    pub fn delivery<D: DeliverySection>(&self) -> Option<&D> {
        let delivery = self.delivery.as_deref()?;
        (delivery as &dyn Any).downcast_ref::<D>()
    }

    /// Whether it gives `field`: a value, a list or a table that is not empty, or a flag that is
    /// on.
    fn gives(&self, field: PipelineField) -> bool {
        let keys = &self.keys;
        match field {
            PipelineField::Script => keys.script.is_some(),
            PipelineField::Range => keys.range.is_some(),
            PipelineField::MinRange => keys.min_range.is_some(),
            PipelineField::ClearLine => keys.clear_line.is_some(),
            PipelineField::CooldownMs => keys.cooldown_ms.is_some(),
            PipelineField::Cost => !keys.cost.is_empty(),
            PipelineField::WindupMs => keys.windup_ms.is_some(),
            PipelineField::ClampToRange => keys.clamp_to_range,
            PipelineField::Trips => keys.trips,
            PipelineField::Toggle => keys.toggle.is_some(),
            PipelineField::Channel => keys.channel.is_some(),
            PipelineField::Hold => keys.hold.is_some(),
            PipelineField::Charges => keys.charges.is_some(),
            PipelineField::Charging => keys.charging.is_some(),
            PipelineField::Passive => keys.passive.is_some(),
            PipelineField::CooldownHolder => keys.cooldown_holder == CooldownHolder::Player,
            PipelineField::Delivery => self.delivery.is_some(),
            PipelineField::Params => !keys.params.is_empty(),
            PipelineField::OnResolve => !self.on_resolve.is_empty(),
            PipelineField::OnHit => !self.on_hit.is_empty(),
            PipelineField::OnEnd => !self.on_end.is_empty(),
            PipelineField::OnChannelTick => !self.on_channel_tick.is_empty(),
        }
    }

    /// The first field of the pipeline it gives that its kind never takes, or does not give that
    /// its kind always takes.
    pub fn misused(&self) -> Option<PipelineField> {
        let takes = self.section.takes();
        PipelineField::ALL
            .iter()
            .copied()
            .find(|&field| match takes.of(field) {
                Takes::Never => self.gives(field),
                Takes::May => false,
                Takes::Must => !self.gives(field),
            })
    }

    /// Its kind, as its section gives it.
    pub fn kind(&self) -> ActionKind {
        self.section.kind()
    }

    /// Its kind's section, when its kind's is an `S`.
    pub fn section<S: KindSection>(&self) -> Option<&S> {
        (&*self.section as &dyn Any).downcast_ref::<S>()
    }

    /// The filters its data names: its targeting's.
    pub fn filters(&self) -> impl Iterator<Item = &FilterData> + '_ {
        match &self.keys.targeting {
            Targeting::Unit(filters) => filters.as_slice(),
            Targeting::None | Targeting::Point | Targeting::Direction => &[],
        }
        .iter()
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use std::sync::Arc;

    use crate::action_data::ActionData;
    use crate::action_keys::ActionKeys;
    use crate::kind_section::KindSection;
    use crate::targeting::Targeting;

    impl ActionData {
        /// An action of `section`'s kind, of `targeting` and nothing more, as a table that names
        /// its kind and its targeting alone reads.
        pub fn of(targeting: Targeting, section: impl KindSection) -> Self {
            Self {
                keys: ActionKeys::new(targeting),
                delivery: None,
                section: Arc::new(section),
                on_resolve: Vec::new(),
                on_hit: Vec::new(),
                on_end: Vec::new(),
                on_channel_tick: Vec::new(),
            }
        }
    }
}

#[cfg(test)]
mod tests;
