use std::num::NonZeroU32;

use campfire_common::{Tick, Ticks};
use campfire_declarations::{BookCx, BookError, ById, ByIdBuilder, PerId, Section, SectionTable};
use campfire_script::{ApiVersion, DataSection, DataTable, Status};
use campfire_values::UnitType;
use serde::{Deserialize, Serialize};

use crate::contracts::lifespan::Lifespan;

/// A unit type's `lifespan` section: the milliseconds each of its units lives from its spawn, at
/// the end of which it leaves with no death (04-capabilities/00-overview.md, A type may end its
/// units' lives).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LifespanData {
    pub ms: NonZeroU32,
}

impl DataSection for LifespanData {
    const TABLE: DataTable = DataTable::new("A unit type's `lifespan`");
}

impl Section for LifespanData {
    const TABLE: SectionTable = SectionTable::UnitType;
    const KEY: &'static str = "lifespan";
    const STATUS: Status = Status::Runs(ApiVersion::FIRST);
}

/// How long each unit of a type of a `lifespan` lives, a tick at the least.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TypeLifespan(Ticks);

impl TypeLifespan {
    /// The lifespan of each unit type that stands with a `lifespan`.
    #[expect(
        clippy::unnecessary_wraps,
        reason = "a book's builder takes the build's signature"
    )]
    pub(crate) fn book(cx: &BookCx<'_>) -> Result<ById<UnitType, Self>, BookError> {
        let mut book = ByIdBuilder::default();
        for unit in cx.standing() {
            if let Some(LifespanData { ms }) = unit.data.section() {
                let ticks = cx.rate().duration(ms.get().into());
                let ticks = ticks.expect("a `u32` of milliseconds counts in ticks");
                book.set(unit.unit_type, Self(ticks));
            }
        }
        Ok(book.build())
    }

    /// The life of a unit that spawns in the tick that starts at `now`.
    pub(crate) const fn from(self, now: Tick) -> Lifespan {
        Lifespan::until(now.after(self.0))
    }
}

impl PerId<UnitType> for TypeLifespan {
    const SCRIPTS_ONLY: bool = false;
}
