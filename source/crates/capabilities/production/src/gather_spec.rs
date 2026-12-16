use std::num::NonZeroU32;

use campfire_actions::LoadedAction;
use campfire_common::Ticks;
use campfire_declarations::{BookCx, BookError, ById, ByIdBuilder, PerId};
use campfire_math::Distance;
use campfire_names::{Filter, TagNames};
use campfire_players::{ResourceAmount, ResourceBook};
use campfire_sim::MatchRate;
use campfire_stats::{StatBook, UnitStats};
use campfire_units::{StatId, UnitTypes};
use campfire_values::{ActionId, NameId, Named, ResourceId, TimeTooLarge, UnknownName};

use crate::Production;
use crate::error::ProductionDataError;
use crate::gather_data::GatherData;
use crate::gatherer::Load;

/// What a gather action runs: the player resource it gathers, the most a trip carries, what each
/// windup takes of it, at most `take`, how far from its node it looks for another, how long its
/// worker stands at a drop-off before its load joins its player's, the stat whose whole part
/// joins each load of its resource, and the filters, in order, of the units of its worker's player
/// it regroups at, none for a worker whose loop ends when it has nowhere to go.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GatherSpec {
    pub resource: ResourceId,
    pub take: NonZeroU32,
    pub unit: NonZeroU32,
    pub bounce: Distance,
    pub deliver: Ticks,
    pub bonus: Option<StatId>,
    pub regroup: Box<[Filter]>,
}

/// What a gather's spec resolves its data by: the mode's player resources and stats, where it
/// declares them, the match's tags, and its rate.
#[derive(Debug, Clone, Copy)]
pub(crate) struct GatherNames<'a> {
    pub(crate) resources: Option<&'a ResourceBook>,
    pub(crate) stats: Option<&'a StatBook>,
    pub(crate) tags: &'a TagNames,
    pub(crate) rate: MatchRate,
}

impl PerId<ActionId> for GatherSpec {
    const SCRIPTS_ONLY: bool = false;
}

impl GatherSpec {
    /// What each gather gathers, carries, takes at each windup, looks for another node within,
    /// stands at a drop-off for, gains beside its load and regroups at; an error for a resource,
    /// a stat or a tag the mode does not declare, a unit past the take, or a time too large to
    /// count in ticks.
    pub fn book(cx: &BookCx<'_>) -> Result<ById<ActionId, Self>, BookError> {
        let names = GatherNames {
            resources: cx.book_if::<ResourceBook>()?,
            stats: cx.book_if::<StatBook>()?,
            tags: cx.fact::<UnitTypes>()?.tags(),
            rate: cx.rate(),
        };
        let mut book = ByIdBuilder::default();
        for action in LoadedAction::all(cx)? {
            if let Some(spec) = Self::of(&action, names)? {
                book.set(action.action, spec);
            }
        }
        Ok(book.build())
    }

    /// What `action` gathers, of `names`, when it is a gather; an error as `book` gives one.
    pub(crate) fn of(
        action: &LoadedAction<'_>,
        names: GatherNames<'_>,
    ) -> Result<Option<Self>, BookError> {
        let Some(data) = action.section::<GatherData>() else {
            return Ok(None);
        };
        let resource = Production::resource(names.resources, &data.resource);
        let unit = data.unit.unwrap_or(data.take);
        if unit > data.take {
            return Err(action.at().rule(ProductionDataError::UnitPastTake));
        }
        let deliver = names.rate.ticks(data.deliver_ms.unwrap_or(0));
        let bonus = data.bonus.as_ref().map(|bonus| {
            let found = names.stats.and_then(|stats| stats.named(bonus));
            found.ok_or_else(|| action.at().unknown(UnknownName::new(StatId::NAMES, bonus)))
        });
        let regroup = (data.regroup.iter())
            .map(|filter| Filter::resolve(filter, names.tags))
            .collect::<Result<_, _>>()
            .map_err(|name| action.at().unknown(name))?;
        Ok(Some(Self {
            resource: resource.map_err(|name| action.at().unknown(name))?,
            take: data.take,
            unit,
            bounce: data.bounce.unwrap_or_default(),
            deliver: deliver.ok_or_else(|| action.at().rule(TimeTooLarge))?,
            bonus: bonus.transpose()?,
            regroup,
        }))
    }

    /// What a worker of `stats` delivers of `load`: its amount, and the whole part of the worker's
    /// stat of its bonus, none below 0, beside a load of its resource, as Zero Hour's supply center
    /// adds a gatherer's boost to each delivery whatever its boxes (04-capabilities/production.md,
    /// A gatherer's delivery may take a bonus).
    pub(crate) fn delivery(&self, load: Load, stats: Option<&UnitStats>) -> ResourceAmount {
        let bonus = self
            .bonus
            .filter(|_| load.resource == self.resource)
            .and_then(|stat| stats?.values().get(stat.index()).copied())
            .map_or(0, |value| value.floor().max(0));
        ResourceAmount {
            resource: load.resource,
            amount: i64::from(load.amount).saturating_add(bonus),
        }
    }
}
