use campfire_common::NamedEnum;
use campfire_values::Block;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::targeting::Targeting;

/// What is special about an action, beside the pipeline every action runs. The release runs the
/// kinds whose sections its modules register (04-capabilities/actions.md, Each kind owns its
/// section).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, NamedEnum)]
pub enum ActionKind {
    #[default]
    Cast,
    Attack,
    Use,
    Train,
    Research,
    Build,
    Gather,
    Enter,
    /// An action its unit's type runs as the unit dies, which sits in no slot.
    Death,
    /// An action a unit runs as it takes a pickup it touches, which sits in no slot.
    Pickup,
    /// An action a crusher runs at a unit it drives over, which sits in no slot.
    Crush,
    /// An action a modifier's source runs at its carrier each interval, which sits in no slot.
    Interval,
    /// An action a modifier's source, or its carrier for one of no source, runs at its carrier
    /// as its instance starts, which sits in no slot.
    Start,
    /// An action a run's aircraft runs at its target at each drop, which sits in no slot
    /// (04-capabilities/airfields.md, A drop is an action cast at the run's target).
    Drop,
}

impl ActionKind {
    /// What an action of the kind may aim at when it sits in no slot, which the actions' rule
    /// keeps out of every slot and loadout; none for a kind a slot holds.
    pub const fn unslotted(self) -> Option<UnslottedAim> {
        match self {
            Self::Cast
            | Self::Attack
            | Self::Use
            | Self::Train
            | Self::Research
            | Self::Build
            | Self::Gather
            | Self::Enter => None,
            Self::Death => Some(UnslottedAim::UnitOrNone),
            Self::Pickup | Self::Crush | Self::Interval | Self::Start => Some(UnslottedAim::Unit),
            Self::Drop => Some(UnslottedAim::Point),
        }
    }

    /// The block that keeps a unit from starting an action of the kind; a slot of a unit's use
    /// group starts as a use whatever its kind (`UseGroup::group`). A death runs from no slot, so
    /// nothing starts one; a unit whose tags block a use takes no pickup.
    pub const fn block(self) -> Block {
        match self {
            Self::Cast => Block::Cast,
            Self::Attack => Block::Attack,
            Self::Use | Self::Build | Self::Gather | Self::Enter | Self::Pickup => Block::Use,
            Self::Train | Self::Research => Block::Produce,
            Self::Death => panic!("a death action sits in no slot"),
            Self::Crush => panic!("a crush action sits in no slot"),
            Self::Interval => panic!("an interval action sits in no slot"),
            Self::Start => panic!("a start action sits in no slot"),
            Self::Drop => panic!("a drop action sits in no slot"),
        }
    }
}

/// What an action of a kind that sits in no slot may aim at, as the thing that runs it gives its
/// target: a unit, a unit or nothing, or a point (04-capabilities/actions.md, An action of no slot
/// aims as its runner gives).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnslottedAim {
    Unit,
    UnitOrNone,
    Point,
}

impl UnslottedAim {
    /// Whether `targeting` aims as it may.
    pub const fn holds(self, targeting: &Targeting) -> bool {
        matches!(
            (self, targeting),
            (Self::Unit | Self::UnitOrNone, Targeting::Unit(_))
                | (Self::UnitOrNone, Targeting::None)
                | (Self::Point, Targeting::Point)
        )
    }
}

/// Written and read as serde's derive does a unit variant, as data names a kind.
impl Serialize for ActionKind {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.serialize_member(serializer)
    }
}

impl<'de> Deserialize<'de> for ActionKind {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::deserialize_member(deserializer)
    }
}

#[cfg(test)]
mod tests {
    use campfire_codec::Toml;
    use serde::Deserialize;

    use super::*;

    #[test]
    fn each_aim_of_no_slot_holds_exactly_its_targetings() {
        let targetings = [
            Targeting::None,
            Targeting::Point,
            Targeting::Direction,
            Targeting::Unit(Vec::new()),
        ];
        let held = |aim: UnslottedAim| {
            let held = targetings.iter().map(|targeting| aim.holds(targeting));
            held.collect::<Vec<_>>()
        };
        assert_eq!(held(UnslottedAim::Unit), [false, false, false, true]);
        assert_eq!(held(UnslottedAim::UnitOrNone), [true, false, false, true]);
        assert_eq!(held(UnslottedAim::Point), [false, true, false, false]);
    }

    #[test]
    fn each_kind_is_named_as_data_writes_it() {
        #[derive(Debug, Deserialize)]
        struct Written {
            kind: ActionKind,
        }
        for kind in ActionKind::ALL {
            let text = format!("kind = \"{}\"", kind.name());
            assert_eq!(Toml::parse::<Written>(&text).unwrap().kind, kind);
        }
    }
}
