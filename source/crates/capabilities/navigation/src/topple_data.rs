use campfire_common::Ticks;
use campfire_declarations::{BookCx, BookError, ById, ByIdBuilder, PerId, Section, SectionTable};
use campfire_script::{ApiVersion, DataSection, DataTable, Status};
use campfire_sim::{MatchRate, SimTick};
use campfire_values::UnitType;
use serde::{Deserialize, Serialize};

/// A unit type's `topple` section: a crusher whose crush selects its unit fells it in place of its
/// crush, and the felled unit lies `keep_ms` before it goes (04-capabilities/navigation.md, A type
/// may topple).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToppleData {
    pub keep_ms: u32,
}

impl DataSection for ToppleData {
    const TABLE: DataTable = DataTable::new("A unit type's `topple`");
}

impl Section for ToppleData {
    const TABLE: SectionTable = SectionTable::UnitType;
    const KEY: &'static str = "topple";
    const STATUS: Status = Status::Runs(ApiVersion::FIRST);
}

impl PerId<UnitType> for ToppleData {
    const SCRIPTS_ONLY: bool = false;
}

impl ToppleData {
    /// The topple of each type that stands and topples.
    #[expect(
        clippy::unnecessary_wraps,
        reason = "a book's builder takes the build's signature"
    )]
    pub(crate) fn book(cx: &BookCx<'_>) -> Result<ById<UnitType, Self>, BookError> {
        let mut book = ByIdBuilder::default();
        for unit in cx.standing() {
            if let Some(&topple) = unit.data.section::<Self>() {
                book.set(unit.unit_type, topple);
            }
        }
        Ok(book.build())
    }

    /// The ticks a felled unit lies at `rate`, `SimTick::FRAME_MOST` at the least, so the send
    /// of the frame that felled it holds its fall, as a death's keep is.
    pub(crate) fn lies(self, rate: MatchRate) -> Ticks {
        let ticks = rate
            .duration(u64::from(self.keep_ms))
            .expect("a u32 of milliseconds at a u32 rate counts in a u64 of ticks");
        ticks.max(SimTick::FRAME_MOST)
    }
}
