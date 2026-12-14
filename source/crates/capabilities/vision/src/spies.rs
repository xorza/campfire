use campfire_declarations::{BookCx, BookError, ById, ByIdBuilder, PerId};
use campfire_names::Filter;
use campfire_units::UnitTypes;
use campfire_values::{TagSet, UnitType};

use crate::vision_data::VisionData;

/// A unit type's spies, package data and not state: the units each spies on, and the tags its
/// unit holds while it spies (04-capabilities/vision.md, A type may spy).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spies(Box<[Spy]>);

/// One spy of a type: the units it spies on, as its unit's team regards theirs, while its unit's
/// tags pass `requires`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spy {
    pub on: Filter,
    pub requires: Filter,
}

impl PerId<UnitType> for Spies {
    const SCRIPTS_ONLY: bool = false;
}

impl FromIterator<Spy> for Spies {
    fn from_iter<I: IntoIterator<Item = Spy>>(spies: I) -> Self {
        Self(spies.into_iter().collect())
    }
}

impl Spies {
    /// The units each spy spies on while its unit holds `tags`, of those whose tags it requires.
    pub(crate) fn on(&self, tags: TagSet) -> impl Iterator<Item = Filter> + '_ {
        (self.0.iter())
            .filter(move |spy| spy.requires.selects_tags(tags))
            .map(|spy| spy.on)
    }

    /// The spies of each unit type whose `vision` section spies, their tags among the match's; an
    /// error for a tag the match does not have.
    pub(crate) fn book(cx: &BookCx<'_>) -> Result<ById<UnitType, Self>, BookError> {
        let tags = cx.fact::<UnitTypes>()?.tags();
        let mut book = ByIdBuilder::default();
        for unit in cx.types() {
            let Some(vision) = unit.data.section::<VisionData>() else {
                continue;
            };
            if vision.spies.is_empty() {
                continue;
            }
            let spies = (vision.spies.iter())
                .map(|spy| {
                    let filter = |data| Filter::resolve(data, tags);
                    Ok(Spy {
                        on: filter(&spy.on)?,
                        requires: filter(spy.requires.filter())?,
                    })
                })
                .collect::<Result<Self, _>>()
                .map_err(|name| unit.at().unknown(name))?;
            book.set(unit.unit_type, spies);
        }
        Ok(book.build())
    }
}
