use campfire_common::DeclaredName;
use campfire_declarations::{PatchError, Patched, Section, SectionTable};
use campfire_script::{ApiVersion, Status};
use campfire_script::{DataSection, DataTable};
use campfire_values::TagFilterData;
use serde::{Deserialize, Deserializer, Serialize};

use crate::assists_data::AssistsData;
use crate::defense_data::DefenseData;
use crate::deploy_data::DeployData;
use crate::mine_data::MineData;
use crate::on_death_data::OnDeathData;
use crate::pulse_data::PulseData;
use crate::response_data::ResponseData;

/// A unit type's `combat` section: it holds the life pool, stays when it dies or despawns, and
/// takes damage through the mode's armor it names, or through the first of `armors` whose test its
/// tags pass, whole with none; its unit runs the actions of the kind `death` that `deaths` names as
/// it dies, fires each attack of `pulses` at its own place and each of `defenses` at the unit its
/// scan tracks, is a field of mines by `mine`, answers the damage it takes by `responses`, and its
/// allies' calls for help by `assists`, holds its `struck` modifier as a damage takes its life
/// (04-capabilities/combat.md, A type may hold its own struck modifier), and deploys to attack by
/// `deploy` (04-capabilities/combat.md, A type may deploy to attack). Its weapons are actions in
/// its slots.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CombatData {
    pub on_death: OnDeathData,
    pub armor: Option<DeclaredName>,
    pub armors: Vec<TaggedArmorData>,
    pub deaths: Vec<DeclaredName>,
    pub pulses: Vec<PulseData>,
    pub defenses: Vec<DefenseData>,
    pub mine: Option<MineData>,
    pub responses: Vec<ResponseData>,
    pub assists: Option<AssistsData>,
    pub struck: Option<DeclaredName>,
    pub deploy: Option<DeployData>,
}

impl CombatData {
    /// Whether it holds pulses and nothing else, of which a type of no life holds no more.
    pub(crate) fn pulses_alone(&self) -> bool {
        let rest = Self {
            pulses: Vec::new(),
            ..self.clone()
        };
        !self.pulses.is_empty() && rest == Self::default()
    }
}

/// An armor of the mode's a unit takes damage through while its tags pass `when`
/// (04-capabilities/combat.md, Armor by tags).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaggedArmorData {
    pub when: TagFilterData,
    pub armor: DeclaredName,
}

/// A unit type's `combat` as a tool writes it in part, over the defaults it lies on.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CombatPatch {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub on_death: Option<OnDeathData>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub armor: Option<DeclaredName>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub armors: Option<Vec<TaggedArmorData>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deaths: Option<Vec<DeclaredName>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pulses: Option<Vec<PulseData>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub defenses: Option<Vec<DefenseData>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mine: Option<MineData>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub responses: Option<Vec<ResponseData>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub assists: Option<AssistsData>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub struck: Option<DeclaredName>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deploy: Option<DeployData>,
}

impl Patched for CombatData {
    type Patch = CombatPatch;

    fn from_patch(patch: CombatPatch) -> Result<Self, PatchError> {
        Ok(Self {
            on_death: patch.on_death.unwrap_or_default(),
            armor: patch.armor,
            armors: patch.armors.unwrap_or_default(),
            deaths: patch.deaths.unwrap_or_default(),
            pulses: patch.pulses.unwrap_or_default(),
            defenses: patch.defenses.unwrap_or_default(),
            mine: patch.mine,
            responses: patch.responses.unwrap_or_default(),
            assists: patch.assists,
            struck: patch.struck,
            deploy: patch.deploy,
        })
    }
}

impl<'de> Deserialize<'de> for CombatData {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::read_patch(deserializer)
    }
}

impl DataSection for CombatData {
    const TABLE: DataTable = DataTable::new("A unit type's `combat`");
}

impl Section for CombatData {
    const TABLE: SectionTable = SectionTable::AnyType;
    const KEY: &'static str = "combat";
    const STATUS: Status = Status::Runs(ApiVersion::FIRST);
}
