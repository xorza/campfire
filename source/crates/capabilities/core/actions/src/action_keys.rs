use std::collections::BTreeMap;

use campfire_codec::{StructFields, TomlTable, TomlValue};
use campfire_common::DeclaredName;
use campfire_values::{ActionId, Number, PackagePath, Param, Ranked, TagFilterData, TextId};
use serde::{Deserialize, Serialize};

use crate::action_cooldown::{ActionCooldown, PlayerCooling, SlotCooling};
use crate::action_kind::ActionKind;
use crate::cooldown_holder::CooldownHolder;
use crate::delivery_section::DeliverySection;
use crate::kind_section::KindSection;
use crate::range_field::RangeField;
use crate::targeting::Targeting;

/// The keys of an action's table that the pipeline reads, every kind's, but its kind's name,
/// which its section gives, its delivery and its lists, which read with the release's readers. A
/// tool writes an action through them, beside its kind's section (03-game-scripting.md, A section
/// has a partial form).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActionKeys {
    /// The message of the name players see, which an avatar's or a loadout's action needs.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<TextId>,
    /// The script, if the action needs one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub script: Option<PackagePath>,
    pub targeting: Targeting,
    /// The tags its unit must pass for it to start, for its passive to hold, and for an attack to
    /// be chosen as a weapon; it keeps its slot whatever they are (04-capabilities/actions.md, An
    /// action may need tags).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub when: Option<TagFilterData>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub range: Option<Ranked<RangeField>>,
    /// The meters nearer than which it takes no target (04-capabilities/actions.md, An action may
    /// keep a minimum range).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_range: Option<Ranked<Number>>,
    /// The meters the ground may rise above the line from its unit to its target, past which the
    /// target lies out of its reach (04-capabilities/combat.md, An attack may need a clear line).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clear_line: Option<Ranked<Number>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cooldown_ms: Option<Ranked<Number>>,
    /// In each pool of the caster it names, and each resource of the caster's player.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub cost: BTreeMap<DeclaredName, Ranked<Number>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub windup_ms: Option<Ranked<Number>>,
    /// A target beyond range is moved in, instead of the caster walking.
    #[serde(default, skip_serializing_if = "is_off")]
    pub clamp_to_range: bool,
    /// As it resolves at a unit not friendly to a trap on it, the trap goes off in its place
    /// (04-capabilities/actions.md, A booby trap goes off as its building is used).
    #[serde(default, skip_serializing_if = "is_off")]
    pub trips: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub toggle: Option<Toggle>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub channel: Option<ChannelData>,
    /// The modifier held while the toggle is on or the channel runs.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hold: Option<DeclaredName>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub charges: Option<ChargesData>,
    /// A charged cast.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub charging: Option<ChargeUpData>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub passive: Option<ActionPassiveData>,
    /// Who keeps its cooldown, its unit by default.
    #[serde(default, skip_serializing_if = "CooldownHolder::is_unit")]
    pub cooldown_holder: CooldownHolder,
    /// The action of its package whose cooldown its player keeps for it too, one cooldown for
    /// both (04-capabilities/actions.md, A power's producers share one cooldown).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cooldown_of: Option<DeclaredName>,
    /// Its unit's slot of it is ready its cooldown after the unit comes, by its spawn or its
    /// site's completion (04-capabilities/actions.md, An action may start cooling).
    #[serde(default, skip_serializing_if = "is_off")]
    pub starts_cooling: bool,
    /// Its unit's slot of it stands still while the unit's tags block it
    /// (04-capabilities/actions.md, A cooldown may wait while its action is blocked).
    #[serde(default, skip_serializing_if = "is_off")]
    pub cooldown_waits: bool,
    /// Every player sees its unit's slot of it, once the unit is no site, of its unit's time or
    /// its player's (04-capabilities/actions.md, A cooldown may be public).
    #[serde(default, skip_serializing_if = "is_off")]
    pub public: bool,
    /// Values for the script, as `ctx.params` reads them.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub params: BTreeMap<DeclaredName, Param>,
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's test of a field to skip takes it by reference"
)]
const fn is_off(flag: &bool) -> bool {
    !*flag
}

impl ActionKeys {
    /// The keys of its table's effect lists, which read with the release's readers.
    pub const LISTS: [&'static str; 4] = ["on_resolve", "on_hit", "on_end", "on_channel_tick"];

    /// The key of its table's delivery, whose form its module reads.
    pub const DELIVERY: &'static str = "delivery";

    /// The key of its kind's name, which picks the reader of its section.
    pub const KIND: &'static str = "kind";

    /// The keys of an action's table that the pipeline reads, every kind's, its lists among
    /// them; its kind's section reads the rest.
    pub fn pipeline_keys() -> impl Iterator<Item = &'static str> {
        let keys = StructFields::of::<Self>().iter().copied();
        keys.chain(Self::LISTS).chain([Self::DELIVERY, Self::KIND])
    }

    /// The keys of an action that targets as `targeting`, and gives no other key.
    pub const fn new(targeting: Targeting) -> Self {
        Self {
            name: None,
            script: None,
            targeting,
            when: None,
            range: None,
            min_range: None,
            clear_line: None,
            cooldown_ms: None,
            cost: BTreeMap::new(),
            windup_ms: None,
            clamp_to_range: false,
            trips: false,
            toggle: None,
            channel: None,
            hold: None,
            charges: None,
            charging: None,
            passive: None,
            cooldown_holder: CooldownHolder::Unit,
            cooldown_of: None,
            starts_cooling: false,
            cooldown_waits: false,
            public: false,
            params: BTreeMap::new(),
        }
    }

    /// Who keeps its cooldown, and how: a unit's slot cools as its flags say, whose start and
    /// wait the load refuses on its player's, and a player keeps it under `kept`, its own or the
    /// one it shares; either is public as its flag says.
    pub(crate) const fn cooldown(&self, kept: ActionId) -> ActionCooldown {
        match self.cooldown_holder {
            CooldownHolder::Unit => ActionCooldown::Unit(SlotCooling {
                starts: self.starts_cooling,
                waits: self.cooldown_waits,
                public: self.public,
            }),
            CooldownHolder::Player => ActionCooldown::Player(PlayerCooling {
                kept,
                public: self.public,
            }),
        }
    }

    /// The table of the action of these keys, `section`, the fields of its kind's own, and its
    /// `delivery`, as an action's read takes them apart.
    pub fn table_delivering<K: KindSection + Serialize, D: DeliverySection + Serialize>(
        &self,
        section: &K,
        delivery: &D,
    ) -> TomlTable {
        let mut table = self.table(section);
        table.insert(Self::DELIVERY.to_owned(), TomlValue::of(delivery));
        table
    }

    /// The table of the action of these keys and `section`, the fields of its kind's own, side
    /// by side, as an action's read takes them apart.
    pub fn table<K: KindSection + Serialize>(&self, section: &K) -> TomlTable {
        let mut table: TomlTable = TomlValue::of(self).read().expect("the keys write a table");
        if section.kind() != ActionKind::default() {
            table.insert(Self::KIND.to_owned(), TomlValue::of(&section.kind()));
        }
        let fields: TomlTable = TomlValue::of(section)
            .read()
            .expect("a kind's section writes a table");
        for (key, value) in fields.into_entries() {
            debug_assert!(
                !table.holds(&key),
                "`{key}` is the pipeline's or the kind's"
            );
            table.insert(key, value);
        }
        table
    }
}

/// A toggle's cost, in each pool of the caster it names: paid as each attack goes off, or taken
/// a tick's share at a time of what each second costs (04-capabilities/actions.md, A toggle
/// drains each tick).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Toggle {
    CostPerAttack(BTreeMap<DeclaredName, Ranked<Number>>),
    CostPerSecond(BTreeMap<DeclaredName, SecondCost>),
}

/// What a second of a toggle costs in one pool: an amount, or a share of the pool's maximum,
/// with the share of its maximum below which the pool turns the toggle off.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum SecondCost {
    Amount(Ranked<Number>),
    Share(ShareCost),
}

impl SecondCost {
    /// Each of its numbers: its amount, or its share and the share below which its pool turns
    /// its toggle off.
    pub fn numbers(&self) -> impl Iterator<Item = &Ranked<Number>> {
        let (first, second) = match self {
            Self::Amount(amount) => (amount, None),
            Self::Share(cost) => (&cost.share, cost.off_below.as_ref()),
        };
        [Some(first), second].into_iter().flatten()
    }
}

/// A second's cost of a share of a pool's maximum, `share`, and the share of the maximum below
/// which the pool turns the toggle off, `off_below`, none for a pool that turns it off only as
/// it empties.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShareCost {
    pub share: Ranked<Number>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub off_below: Option<Ranked<Number>>,
}

/// A channel, which starts after `on_resolve` and calls `on_channel_tick` every `tick_ms`, for
/// `duration_ms`, or with none until an order, a stop, its unit's death or a tag ends it; with
/// `damage_interrupts`, damage of more than 0 to its unit cuts it. Its cast's windup spreads by
/// `windup_spread` each way, a fraction below 1 drawn as the cast starts; an order that cuts it
/// waits `wind_down_ms`, and the last given then runs; each tick pays its unit's owner `pays`
/// (04-capabilities/actions.md, A channel with no end).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChannelData {
    #[serde(default)]
    pub duration_ms: Option<Ranked<Number>>,
    pub tick_ms: Ranked<Number>,
    #[serde(default)]
    pub damage_interrupts: bool,
    #[serde(default)]
    pub windup_spread: Option<Ranked<Number>>,
    #[serde(default)]
    pub wind_down_ms: Option<Ranked<Number>>,
    #[serde(default)]
    pub pays: Option<ChannelPaysData>,
}

/// What each tick of a channel pays its unit's owner: `amount` of `resource`, by the unit's level
/// on `track`, from level 1, the last for each level past them; with no track, one amount.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChannelPaysData {
    pub resource: DeclaredName,
    #[serde(default)]
    pub track: Option<DeclaredName>,
    pub amount: Vec<u32>,
}

/// An action's `charges`: the uses it stores, at most `max`, each coming back `recharge_ms`
/// after it is spent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChargesData {
    pub max: Ranked<Number>,
    pub recharge_ms: Ranked<Number>,
}

/// An action's `charge`: a cast that charges from its start, in place of its windup, and
/// resolves when its order is given again or at `max_ms`, whichever is first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChargeUpData {
    pub max_ms: Ranked<Number>,
}

/// An action's `passive`: the modifier of its package its holder holds while the action has a
/// rank, and whether only while the action is off cooldown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActionPassiveData {
    pub modifier: DeclaredName,
    #[serde(default, skip_serializing_if = "is_off")]
    pub while_ready: bool,
}
