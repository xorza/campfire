use std::collections::BTreeMap;

use campfire_common::DeclaredName;
use campfire_declarations::{
    BookCx, BookError, NameSets, PatchError, Patched, Section, SectionTable,
};
use campfire_names::UnknownName;
use campfire_script::{ApiVersion, Status};
use campfire_script::{DataSection, DataTable};
use campfire_stats::{ModifierAppliers, Way};
use campfire_units::PoolId;
use campfire_values::{Named, Names, PackageIndex, Stat};
use serde::{Deserialize, Deserializer, Serialize};

use crate::armor::{Armor, ArmorShare};
use crate::damage_scale_data::DamageScaleData;
use crate::target_modifier_data::TargetModifierData;

/// The mode's `[combat]` section: its damage kinds, its assist window, the pool that is life,
/// the stats its damage rules read, the modifier a struck unit holds, the modifiers an attacker
/// holds by its target's tags, and its armors.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModeCombatData {
    /// The kinds of damage its scripts deal and its `calc_damage` weighs.
    pub damage_kinds: Vec<DeclaredName>,
    /// The kinds a death may be of, the first a damage's that names none
    /// (04-capabilities/combat.md, A death has a kind).
    pub death_kinds: Vec<DeclaredName>,
    /// How long after damage a unit counts as having assisted a kill.
    pub assist_window_ms: Option<u64>,
    /// How long a unit remembers who struck it, at least the assist window; for as long as the
    /// attacker lives, with none (04-capabilities/combat.md, A mode may bound how long a strike is
    /// remembered).
    pub attackers_ms: Option<u64>,
    /// The pool that is life, which damage takes from and heals add to.
    pub life: Option<DeclaredName>,
    pub leech: Option<LeechData>,
    /// The stat that scales the heals its unit receives, by one plus its value.
    pub heal_scale: Option<Stat>,
    /// The stat that scales the damage its unit takes past its armor, and the kinds it spares.
    pub damage_scale: Option<DamageScaleData>,
    /// The modifier of the mode a damage that takes life applies to its target, for its own
    /// duration (04-capabilities/combat.md, A struck unit holds a modifier for a time).
    pub struck: Option<DeclaredName>,
    /// The modifiers an attacker holds by the tags of the target it fired at last, in their order
    /// (04-capabilities/combat.md, An attacker may gain by its target's tags).
    pub target_modifiers: Vec<TargetModifierData>,
    /// Its armors by name, each a share of damage by damage kind, which a unit type names.
    pub armors: BTreeMap<DeclaredName, BTreeMap<DeclaredName, ArmorShare>>,
}

/// The mode's `[combat]` as a tool writes it in part, over the rules package's it lies on.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModeCombatPatch {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub damage_kinds: Option<Vec<DeclaredName>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub death_kinds: Option<Vec<DeclaredName>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub assist_window_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attackers_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub life: Option<DeclaredName>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub leech: Option<LeechData>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub heal_scale: Option<Stat>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub damage_scale: Option<DamageScaleData>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub struck: Option<DeclaredName>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_modifiers: Option<Vec<TargetModifierData>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub armors: Option<BTreeMap<DeclaredName, BTreeMap<DeclaredName, ArmorShare>>>,
}

impl Patched for ModeCombatData {
    type Patch = ModeCombatPatch;

    fn from_patch(patch: ModeCombatPatch) -> Result<Self, PatchError> {
        Ok(Self {
            damage_kinds: patch.damage_kinds.unwrap_or_default(),
            death_kinds: patch.death_kinds.unwrap_or_default(),
            assist_window_ms: patch.assist_window_ms,
            attackers_ms: patch.attackers_ms,
            life: patch.life,
            leech: patch.leech,
            heal_scale: patch.heal_scale,
            damage_scale: patch.damage_scale,
            struck: patch.struck,
            target_modifiers: patch.target_modifiers.unwrap_or_default(),
            armors: patch.armors.unwrap_or_default(),
        })
    }
}

impl<'de> Deserialize<'de> for ModeCombatData {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::read_patch(deserializer)
    }
}

/// The stats by which a source heals from the life its damage took: `attack` from an attack's,
/// `other` from any other damage's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LeechData {
    pub attack: Option<Stat>,
    pub other: Option<Stat>,
}

impl ModeCombatData {
    /// The id among `pools` of the life pool it names; `None` when it names none, and an error
    /// for a pool `pools` does not hold.
    pub fn life_pool(&self, pools: &Names<PoolId>) -> Result<Option<PoolId>, UnknownName> {
        let Some(life) = &self.life else {
            return Ok(None);
        };
        let pool = pools.named(life.as_str());
        Ok(Some(
            pool.ok_or_else(|| UnknownName::new(PoolId::NAMES, life))?,
        ))
    }

    /// Every stat its rules read.
    pub fn stats(&self) -> impl Iterator<Item = &Stat> {
        let leech = self.leech.as_ref();
        [
            leech.and_then(|leech| leech.attack.as_ref()),
            leech.and_then(|leech| leech.other.as_ref()),
            self.heal_scale.as_ref(),
            self.damage_scale.as_ref().map(|scale| &scale.stat),
        ]
        .into_iter()
        .flatten()
    }

    /// Adds that the modifiers it names for a struck unit and for an attacker by its target's tags
    /// are applied by no action, as a damage and a shot apply them.
    #[expect(
        clippy::unnecessary_wraps,
        reason = "a book's builder and an extension take the build's signature"
    )]
    pub(crate) fn applied_ways(
        cx: &BookCx<'_>,
        appliers: &mut ModifierAppliers,
    ) -> Result<(), BookError> {
        let Some(combat) = cx.mode_section::<Self>() else {
            return Ok(());
        };
        let targets = combat
            .target_modifiers
            .iter()
            .map(|target| &target.modifier);
        for modifier in combat.struck.iter().chain(targets) {
            appliers.apply(PackageIndex::MODE, modifier.as_str(), Way::NoAction);
        }
        Ok(())
    }

    /// Adds the armors it names to `sets`, as a unit type names one.
    #[expect(
        clippy::unnecessary_wraps,
        reason = "a book's builder and an extension take the build's signature"
    )]
    pub(crate) fn armor_names(cx: &BookCx<'_>, sets: &mut NameSets) -> Result<(), BookError> {
        let combat = cx.mode_section::<Self>();
        sets.extend(
            Armor::NAMES,
            combat.into_iter().flat_map(|combat| combat.armors.keys()),
        );
        Ok(())
    }
}

impl DataSection for ModeCombatData {
    const TABLE: DataTable = DataTable::new("The mode's `[combat]`");
}

impl DataSection for LeechData {
    const TABLE: DataTable = DataTable::new("The mode's `[combat] leech`");
}

impl Section for ModeCombatData {
    const TABLE: SectionTable = SectionTable::Mode;
    const KEY: &'static str = "combat";
    const STATUS: Status = Status::Runs(ApiVersion::FIRST);
}
