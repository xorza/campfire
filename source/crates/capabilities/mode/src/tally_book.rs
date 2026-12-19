use std::collections::BTreeSet;
use std::sync::Arc;

use bevy_ecs::resource::Resource;
use campfire_declarations::{Book, BookAt, BookCx, BookError, BookPlace, Section};
use campfire_names::{Filter, Filters};
use campfire_players::{GainKind, ResourceBook};
use campfire_sim::Capability;
use campfire_units::UnitTypes;
use campfire_values::{AnyOf, NameId, Names, NamesError, ResourceId, TagFilterData};

use crate::error::TallyError;
use crate::tally_data::{ModeTalliesData, TallyCounts};
use crate::tally_id::TallyId;

/// The mode's tallies, in the order of its `[[tallies]]`, their names resolved; none for a mode of
/// no `[[tallies]]` (04-capabilities/games.md, A player's tallies are the mode's). Package data, not state.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq)]
#[component(immutable)]
pub struct TallyBook(Box<[TallySpec]>);

/// What a tally counts, and the score each count is worth.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TallySpec {
    pub(crate) counts: Counts,
    pub(crate) score: u32,
}

/// What a tally counts, its filters and its resource resolved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Counts {
    Made(Filters),
    Lost(Filters),
    Killed(Filters),
    Earned {
        resource: ResourceId,
        from: Box<[GainKind]>,
    },
}

impl TallyBook {
    /// The tallies of the mode's `[[tallies]]`; an error for a filter's tag or a resource the
    /// match does not have, and for a tally of what the match does not hold: of made units
    /// without production, of losses and kills without combat.
    pub(crate) fn build(cx: &BookCx<'_>) -> Result<Self, BookError> {
        let Some(data) = cx.mode_section::<ModeTalliesData>() else {
            return Ok(Self::default());
        };
        let at = || BookAt::mode(BookPlace::Section(ModeTalliesData::KEY));
        let tags = cx.fact::<UnitTypes>()?.tags();
        let resources = cx.book::<ResourceBook>()?;
        let filters = |filters: &AnyOf<TagFilterData>| {
            filters
                .iter()
                .map(|filter| Filter::resolve(filter.filter(), tags))
                .collect::<Result<Filters, _>>()
                .map_err(|name| at().unknown(name))
        };
        let mut tallies = Vec::with_capacity(data.0.len());
        for tally in &data.0 {
            let counts = match &tally.counts {
                TallyCounts::Made(made) => {
                    cx.require(Capability::Production, at)?;
                    Counts::Made(filters(made)?)
                }
                TallyCounts::Lost(lost) => {
                    cx.require(Capability::Combat, at)?;
                    Counts::Lost(filters(lost)?)
                }
                TallyCounts::Killed(killed) => {
                    cx.require(Capability::Combat, at)?;
                    Counts::Killed(filters(killed)?)
                }
                TallyCounts::Earned(earned) => Counts::Earned {
                    resource: resources
                        .0
                        .try_named(earned.resource.as_str())
                        .map_err(|name| at().unknown(name))?,
                    from: earned.from.iter().copied().collect(),
                },
            };
            tallies.push(TallySpec {
                counts,
                score: tally.score,
            });
        }
        Ok(Self(tallies.into_boxed_slice()))
    }

    /// The names of the mode's tallies, in their order; an error for a name given twice, and for
    /// more tallies than an id holds.
    pub(crate) fn names(cx: &BookCx<'_>) -> Result<Arc<Names<TallyId>>, BookError> {
        let mut names = Names::default();
        let data = cx.mode_section::<ModeTalliesData>();
        for tally in data.into_iter().flat_map(|data| &data.0) {
            names.try_add(tally.name.as_str()).map_err(|error| {
                let at = BookAt::mode(BookPlace::Section(ModeTalliesData::KEY));
                at.rule(match error {
                    NamesError::Repeated => TallyError::Twice(tally.name.clone()),
                    NamesError::Full => TallyError::Many,
                })
            })?;
        }
        Ok(Arc::new(names))
    }

    /// The tallies, by id.
    pub(crate) fn iter(&self) -> impl ExactSizeIterator<Item = &TallySpec> {
        self.0.iter()
    }

    /// The tallies of gains, which the players' resources total.
    pub(crate) fn gains(&self) -> BTreeSet<TallyId> {
        (self.0.iter().enumerate())
            .filter(|(_, tally)| matches!(tally.counts, Counts::Earned { .. }))
            .map(|(at, _)| TallyId::at(at))
            .collect()
    }

    pub(crate) const fn len(&self) -> usize {
        self.0.len()
    }

    pub(crate) const fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl Book for TallyBook {
    const SCRIPTS_ONLY: bool = true;
}
