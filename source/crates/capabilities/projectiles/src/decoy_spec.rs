use campfire_common::Ticks;
use campfire_declarations::{BookCx, BookError, BookPlace, ById, ByIdBuilder, PerId};
use campfire_math::Num;
use campfire_names::{Filter, TagNames, UnknownName};
use campfire_sim::MatchRate;
use campfire_units::UnitTypes;
use campfire_values::{Named, TagFilterData, TagSet, TypeScope, UnitType};

use crate::decoys_data::DecoysData;
use crate::error::DecoysError;

/// A unit type's decoys, resolved: the projectile types they fool, the tags its unit draws them
/// by and throws them by, none for any, the decoy type, its life, a volley's count, the count of
/// them all, the ticks between volleys and before the first, the ticks after its last before
/// they refill, none for its home's refill alone, a draw's chance, and the ticks a projectile
/// flies before it turns (projectiles-that-can-be-shot.md, A type may throw decoys).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DecoySpec {
    pub(crate) fools: Filter,
    pub(crate) when: Option<Filter>,
    pub(crate) throw_when: Option<Filter>,
    pub(crate) unit: UnitType,
    pub(crate) life: Ticks,
    pub(crate) volley: u8,
    pub(crate) total: u16,
    pub(crate) every: Ticks,
    pub(crate) latency: Ticks,
    pub(crate) reload: Option<Ticks>,
    pub(crate) chance: Num,
    pub(crate) delay: Ticks,
}

impl PerId<UnitType> for DecoySpec {
    const SCRIPTS_ONLY: bool = false;
}

impl DecoySpec {
    /// The decoys of each unit type that stands with a `decoys`, its tags and its decoy's type of
    /// its type's package; an error for a tag or a type the package does not have, a decoy type
    /// that does not stand, a chance outside 0 to 1, and a life or a time between volleys of
    /// none.
    pub(crate) fn book(cx: &BookCx<'_>) -> Result<ById<UnitType, Self>, BookError> {
        let tags = cx.fact::<UnitTypes>()?.tags();
        let rate = cx.rate();
        let mut book = ByIdBuilder::default();
        for unit in cx.standing() {
            let Some(data) = unit.data.section::<DecoysData>() else {
                continue;
            };
            let at = || BookPlace::UnitType(unit.place());
            let unknown = |name| BookError::unknown(unit.package, at(), name);
            let broken = |problem| BookError::rule(unit.package, at(), problem);
            let scope = TypeScope::of_package(unit.package);
            let decoy = cx
                .type_named(scope, data.unit.as_str())
                .ok_or_else(|| unknown(UnknownName::new(UnitType::NAMES, &data.unit)))?;
            if cx.type_of(decoy).data.delivers() {
                return Err(broken(DecoysError::Delivered));
            }
            if !(Num::ZERO..=Num::ONE).contains(&data.chance) {
                return Err(broken(DecoysError::Chance));
            }
            if data.life_ms == 0 {
                return Err(broken(DecoysError::Life));
            }
            if data.every_ms == 0 {
                return Err(broken(DecoysError::Every));
            }
            let spec = Self::of(data, decoy, tags, rate).map_err(unknown)?;
            book.set(unit.unit_type, spec);
        }
        Ok(book.build())
    }

    /// The decoys of `data`, of the decoy type `decoy`, their filters' tags of `tags` and their
    /// times in ticks of `rate`, each rounded up, a life, a time between volleys and a reload's a
    /// tick at the least; an error for a tag `tags` lacks.
    pub(crate) fn of(
        data: &DecoysData,
        decoy: UnitType,
        tags: &TagNames,
        rate: MatchRate,
    ) -> Result<Self, UnknownName> {
        let filter = |data: &TagFilterData| Filter::resolve(data.filter(), tags);
        let ticks = |ms: u32| {
            rate.ticks(ms.into())
                .expect("32 bits of milliseconds count in ticks")
        };
        let lasting = |ms: u32| {
            rate.duration(ms.into())
                .expect("32 bits of milliseconds count in ticks")
        };
        Ok(Self {
            fools: filter(&data.fools)?,
            when: data.when.as_ref().map(filter).transpose()?,
            throw_when: data.throw_when.as_ref().map(filter).transpose()?,
            unit: decoy,
            life: lasting(data.life_ms),
            volley: data.volley.get(),
            total: u16::from(data.volley.get()) * u16::from(data.volleys.get()),
            every: lasting(data.every_ms),
            latency: ticks(data.latency_ms),
            reload: data.reload_ms.map(|ms| lasting(ms.get())),
            chance: data.chance,
            delay: ticks(data.delay_ms),
        })
    }

    /// Whether a unit of `tags` draws projectiles off.
    pub(crate) fn draws(&self, tags: TagSet) -> bool {
        self.when.is_none_or(|when| when.selects_tags(tags))
    }

    /// Whether a unit of `tags` throws its volleys.
    pub(crate) fn throws(&self, tags: TagSet) -> bool {
        self.throw_when.is_none_or(|when| when.selects_tags(tags))
    }
}
