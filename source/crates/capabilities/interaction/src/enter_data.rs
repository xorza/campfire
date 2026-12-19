use campfire_common::DeclaredName;
use campfire_declarations::{Section, SectionTable};
use campfire_math::Num;
use campfire_script::{ApiVersion, DataSection, DataTable, Status};
use campfire_values::{FilterData, Share, TagFilterData};
use serde::{Deserialize, Serialize};

/// A unit type's `enter` section, which makes its units containers that others ride in
/// (04-capabilities/interaction.md, A container says who rides): its entry, an action of its
/// package of the `enter` kind, which a rider's use slot runs at it; how many it holds, of each
/// rider's `size` or one each; the riders it takes, those any of its filters selects by their
/// relation to it and their tags, all of them when absent; the milliseconds between two exits; the
/// share of each rider's life most its death deals it; the share of its own life at or below which
/// it takes none and lets every rider out, none when absent; whether one of no player takes its
/// first rider's; the riders it spawns with; where its riders fire from, none when absent, and the
/// tags it holds while they fire, every time when absent (04-capabilities/interaction.md, A rider's
/// fire follows its container's tags); whether its riders see from inside; the modifier of its
/// package each rider holds inside (04-capabilities/combat.md, A container may let its riders fire;
/// 04-capabilities/interaction.md, A garrison's riders see from it; 04-capabilities/combat.md, A
/// container's modifier holds on its riders); the tags it holds while it takes riders, every time
/// when absent (04-capabilities/interaction.md, A bunker is an entry a tag opens); and the share of
/// its life above which a rider leaves to fight as it is ordered to attack, none for riders that
/// stay (04-capabilities/interaction.md, A transport may assault); whether it heals its riders
/// whole, taking only a hurt one and letting each out once its life is whole
/// (04-capabilities/interaction.md, A container may heal its riders whole); whether it shares
/// its riders with its player's other containers of a network, its capacity theirs together
/// (04-capabilities/interaction.md, A container may share its riders with its player's others); the
/// modifiers of its package it holds by the type of its first rider
/// (04-capabilities/interaction.md, A rider may change its container); the milliseconds after its
/// last rider left alive that it dies, none for one that stands empty
/// (04-capabilities/interaction.md, An empty container may fall); and the actions of its package
/// its riders cast as they enter, by their types, and run inside (04-capabilities/interaction.md, A
/// rider may work inside); and the paths its riders leave by, each in turn, 256 at most, none for
/// riders that walk out behind it (04-capabilities/interaction.md, A rider leaves by its
/// container's exit path); and whether, a flier, it lets every rider out at once as it stands on
/// the ground (04-capabilities/interaction.md, A parachute is a flying container).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnterData {
    pub action: DeclaredName,
    pub capacity: u32,
    #[serde(default)]
    pub counts: RiderCount,
    #[serde(default = "every_rider")]
    pub riders: Vec<FilterData>,
    #[serde(default)]
    pub exit_ms: u32,
    #[serde(default = "no_share")]
    pub damage: Share,
    #[serde(default = "no_share")]
    pub full: Share,
    #[serde(default)]
    pub capture: bool,
    #[serde(default)]
    pub payload: Vec<PayloadData>,
    #[serde(default)]
    pub fire: FireData,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fire_when: Option<TagFilterData>,
    #[serde(default)]
    pub sight: bool,
    pub modifier: Option<DeclaredName>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open: Option<TagFilterData>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assault: Option<Share>,
    #[serde(default)]
    pub heals: bool,
    #[serde(default)]
    pub network: bool,
    #[serde(default)]
    pub changes: Vec<ChangeData>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scuttle_ms: Option<u32>,
    #[serde(default)]
    pub work: Vec<WorkData>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exit_paths: Vec<ExitPathData>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub lands: bool,
}

/// The path a container's riders leave by: the point, `[x, z]` meters of its frame, where each
/// comes out, and the one it walks to from there, and the tags the container holds while it lets
/// them out by it, any when absent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExitPathData {
    pub start: [Num; 2],
    pub end: [Num; 2],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<TagFilterData>,
}

/// A rider's work inside a container: the action of its package, of no target, a rider of the
/// unit type `unit` of its package casts as it enters, and runs while it rides.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkData {
    pub unit: DeclaredName,
    pub action: DeclaredName,
}

/// A change of a container by its rider: the modifier of its package it holds while its first
/// rider is of the unit type `unit` of its package.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChangeData {
    pub unit: DeclaredName,
    pub modifier: DeclaredName,
}

/// Where a container's riders fire from: nowhere; its own place, those of the tags of a filter;
/// or its fire points, `[x, z]` meters of its frame, each rider the free one nearest its target.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FireData {
    #[default]
    None,
    Center(TagFilterData),
    Points(Vec<[Num; 2]>),
}

/// What a rider takes of a container's capacity: its type's `size`, as a transport counts
/// `TransportSlotCount`, or one, as a garrison counts each rider.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RiderCount {
    #[default]
    Size,
    One,
}

impl RiderCount {
    /// The room a rider of `size` takes.
    pub const fn room_of(self, size: u32) -> u32 {
        match self {
            Self::Size => size,
            Self::One => 1,
        }
    }
}

/// Riders a container spawns with: `count` of the unit type `unit` of its package.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PayloadData {
    pub unit: DeclaredName,
    pub count: u32,
}

fn every_rider() -> Vec<FilterData> {
    vec![FilterData::all()]
}

const fn no_share() -> Share {
    Share::NONE
}

impl DataSection for EnterData {
    const TABLE: DataTable = DataTable::new("A unit type's `enter`");
}

impl Section for EnterData {
    const TABLE: SectionTable = SectionTable::UnitType;
    const KEY: &'static str = "enter";
    const STATUS: Status = Status::Runs(ApiVersion::FIRST);
}
