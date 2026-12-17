use campfire_common::Ticks;
use campfire_declarations::{BookCx, BookError, ById, ByIdBuilder, PerId, Section, SectionTable};
use campfire_math::Num;
use campfire_script::{ApiVersion, DataSection, DataTable, Status};
use campfire_sim::{MatchRate, SimTick};
use campfire_units::Facing;
use campfire_values::UnitType;
use serde::{Deserialize, Serialize};

/// A unit type's `topple` section: a crusher whose crush selects its unit fells it in place of its
/// crush, and the felled unit lies `keep_ms` before it goes (04-capabilities/navigation.md, A type
/// may topple); a `sideways` one falls to the nearer of its sides (04-capabilities/navigation.md, A
/// topple may fall to its sides).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToppleData {
    pub keep_ms: u32,
    #[serde(default)]
    pub sideways: bool,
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

    /// The way a unit of it that faces `facing` falls, felled `away` from its feller: that way, or,
    /// of a sideways topple, the nearer to it of its facing turned a quarter each way,
    /// counter-clockwise on a tie, as `ToppleUpdate::applyTopplingForce` picks the closest of the
    /// two for a `ToppleLeftOrRightOnly`.
    pub(crate) fn fall(self, away: Facing, facing: Facing) -> Facing {
        if !self.sideways {
            return away;
        }
        let quarter = Num::int(90);
        let left = Facing::of(facing.degrees() + quarter);
        let right = Facing::of(facing.degrees() - quarter);
        if left.apart(away) <= right.apart(away) {
            left
        } else {
            right
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sideways_topple_falls_to_its_side_nearer_the_way_from_its_feller() {
        // A unit facing 30° falls to 120° or −60°, 300°: felled toward 100°, 20° from 120°, it
        // falls to 120°; toward 250°, 50° from 300°, to 300°; along its own line, 90° from each,
        // counter-clockwise, to 120°. One that topples any way falls the way it was felled.
        let degrees = |value: i64| Facing::of(Num::int(value));
        let sideways = ToppleData {
            keep_ms: 0,
            sideways: true,
        };
        let any = ToppleData {
            sideways: false,
            ..sideways
        };
        let faces = degrees(30);
        assert_eq!(sideways.fall(degrees(100), faces), degrees(120));
        assert_eq!(sideways.fall(degrees(250), faces), degrees(300));
        assert_eq!(sideways.fall(degrees(30), faces), degrees(120));
        assert_eq!(any.fall(degrees(250), faces), degrees(250));
    }
}
