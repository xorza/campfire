use std::error::Error;
use std::fmt;

use campfire_actions::ActionKind;
use campfire_common::{DeclaredName, EnumAll};
use campfire_math::Num;
use campfire_script::CapabilityRefusal;
use campfire_sim::Capability;
use thiserror::Error;

use crate::spawn_spec::SpawnSpec;

/// Why a unit type breaks a rule of production. Packages are untrusted, so each is an expected
/// failure.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ProductionDataError {
    /// A supply of a unit type in a mode that counts none.
    #[error("a supply in a mode that counts none")]
    SupplyUncounted,
    /// A train in the slots of a unit type with no queue to train in.
    #[error("train {0} sits on a unit type with no queue")]
    NoQueue(DeclaredName),
    /// A train that aims at something, where it takes no target.
    #[error("a train takes no target")]
    TrainAims,
    /// A research that aims at something, where it takes no target.
    #[error("a research takes no target")]
    ResearchAims,
    /// A train that makes a projectile or an area type, whose units only actions deliver.
    #[error("a train makes a projectile or an area type")]
    Trained,
    /// A train that makes a unit type that does not walk out of its producer.
    #[error("a train makes a unit type that walks")]
    TrainStands,
    /// A build that aims at something but a point.
    #[error("a build aims at a point")]
    BuildAims,
    /// A gather that aims at something but a unit its filter selects.
    #[error("a gather aims at a unit its filter selects")]
    GatherAims,
    /// A gather whose `unit` takes more than its whole trip's `take`.
    #[error("a gather's unit passes its take")]
    UnitPastTake,
    /// A free unit or a kept spawn of a projectile or an area type, whose units only actions
    /// deliver.
    #[error("a free unit or a kept spawn is of a projectile or an area type")]
    LeaverDelivered,
    /// A rebuild whose builder's slots hold no build of the type it rebuilds.
    #[error("a rebuild's builder holds no build of its type")]
    RebuildUnbuilt,
    /// A free unit or a kept spawn of a type that does not walk out of its exit.
    #[error("a free unit's or a kept spawn's type does not walk")]
    LeaverStands,
    /// A kept spawn of a type of no life, which would never die to come back.
    #[error("a kept spawn's type has no life")]
    SpawnUnliving,
    /// A repair of neither `share` nor `amount`, or of both.
    #[error("a repair heals by one of `share` and `amount`")]
    RepairRates,
    /// A repair of an amount below none, which would hurt.
    #[error("a repair's amount is below 0")]
    RepairHurts,
    /// A follow that mends its maker, of a type that does not repair.
    #[error("a follow mends its maker only of a type that repairs")]
    MendUnrepaired,
    /// A leader of a life of its own, which a fight would wear down beside its spawns.
    #[error("a leader of its spawns has no life of its own")]
    LeaderLives,
    /// A leader of a body of its own, as it stands at its spawns' centre among them.
    #[error("a leader of its spawns has no body of its own")]
    LeaderBody,
    /// A leader that walks, as it stands at its spawns' centre and they walk.
    #[error("a leader of its spawns does not walk")]
    LeaderWalks,
    /// A type's `spawns` of no unit type, or of more than a spawner's turn counts.
    #[error("a type's `spawns` take 1 to {most} unit types, not {0}", most = SpawnSpec::MOST_TYPES)]
    SpawnTypes(usize),
    /// A build whose unit type has no body, or a circle of no radius, or a type that flattens the
    /// ground of no body.
    #[error("its building has no body")]
    NoBody,
    /// A build whose site starts at no life: its `start_life` is 0, or missing for a building
    /// with the life pool.
    #[error("its building's site starts at no life")]
    StartLife,
    /// A power speed whose `min` is 0, under which a player of no power would never finish.
    #[error("a power speed's `min` is above 0")]
    PowerMin,
    /// A power speed whose `min` passes its `max`.
    #[error("a power speed's `min` passes its `max`")]
    PowerMinPastMax,
    /// A power speed that slows an action kind production times not.
    #[error("a power speed slows trains, researches and builds, not {}", .0.name())]
    PowerSlows(ActionKind),
    /// A mode's `[limits]` of more keys than a key's place counts: its count, and the most.
    #[error("the mode names {count} limits, past the most, {most}")]
    Limits { count: usize, most: usize },
}

/// Why the production capability refused a script call: a script gave it a value it does not
/// take.
#[derive(Debug, Clone, Copy, PartialEq, Eq, EnumAll)]
pub enum ProductionRefusal {
    /// A count of supply in a mode that counts none.
    NoSupply,
    /// A count of power in a mode that counts none.
    NoPower,
    /// A node's amount below 0 or past the most a node holds.
    NotAnAmount,
    /// A filter of making units of relations other than `all`.
    NotTagsAlone,
}

impl CapabilityRefusal for ProductionRefusal {
    const CAPABILITY: Capability = Capability::Production;
    const CASES: &'static [Self] = &Self::ALL;

    fn message(self) -> &'static str {
        match self {
            Self::NoSupply => "the mode counts no supply",
            Self::NoPower => "the mode counts no power",
            Self::NotAnAmount => "a node's amount is a whole number from 0 to 4,294,967,295",
            Self::NotTagsAlone => {
                "a filter of making units selects by tags alone, its relations all"
            }
        }
    }
}

/// A producer's point, `[x, z]`, with a coordinate past `Vec3::BOUND`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PointPastBound(pub [Num; 2]);

impl fmt::Display for PointPastBound {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [x, z] = self.0;
        write!(f, "[{x}, {z}] lies past 2²⁰ m of its producer")
    }
}

impl Error for PointPastBound {}
