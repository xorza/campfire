use campfire_actions::{ActionKeys, ListHook, Targeting};
use campfire_codec::TomlTable;
use campfire_common::DeclaredName;
use campfire_math::Num;
use campfire_stats::IntervalActionData;
use campfire_values::{FilterData, FilterTag, Number, Scalar, TagFilterData};

use crate::zero_hour::format::ini::damage_type::DamageType;
use crate::zero_hour::format::ini::death_type::DeathType;
use crate::zero_hour::modifiers::imported_modifier::ImportedModifier;
use crate::zero_hour::rules::poison_profile::PoisonProfile;
use crate::zero_hour::rules::rules_names::RulesNames;
use crate::zero_hour::stages::combat_import::imported_weapon::ModifierHit;
use crate::zero_hour::types::damage_effect::DamageEffect;

/// The poison a weapon's hit of `POISON` leaves on a unit a poison hurts, of the amount the
/// weapon deals, the death it kills by and the game's profile: its modifier, `poisoned_<amount>`,
/// held for the profile's duration, whose interval runs its action, `poison_<amount>`, the amount
/// of `POISON` again from the poisoner, each name followed by its death's kind but for
/// `POISONED`, as `PoisonedBehavior` deals its damage of the death type of the hit
/// (09-zero-hour.md, A poison is its hit's modifier).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct WeaponPoison {
    amount: Num,
    death: DeathType,
    profile: PoisonProfile,
}

impl WeaponPoison {
    /// The poison of a weapon of `kind` that deals `amount` and kills by `death`, of `profile`;
    /// none for a weapon of another kind, or of no damage, whose poison never hurts.
    pub(crate) fn of(
        kind: DamageType,
        amount: Num,
        death: DeathType,
        profile: PoisonProfile,
    ) -> Option<Self> {
        (kind == DamageType::Poison && amount > Num::ZERO).then_some(Self {
            amount,
            death,
            profile,
        })
    }

    /// Its hit: its modifier, on a unit of the tag `poisonable`.
    pub(crate) fn hit(self, names: &RulesNames) -> ModifierHit {
        ModifierHit {
            victims: TagFilterData::new([FilterTag {
                name: names.poisonable.clone(),
                negated: false,
            }]),
            modifier: self.modifier_id(),
        }
    }

    /// The suffix its amount names its modifier and its action by: the shortest decimal that
    /// reads back to it, `_` for its point.
    fn suffix(self) -> String {
        let amount = format!("{:?}", self.amount).replace('.', "_");
        match self.death {
            DeathType::Poisoned => amount,
            death => format!("{amount}_{}", death.kind()),
        }
    }

    /// The id of its modifier.
    pub(crate) fn modifier_id(self) -> DeclaredName {
        DeclaredName::new(&format!("poisoned_{}", self.suffix())).expect("a short name")
    }

    /// The id of its interval's action.
    pub(crate) fn action_id(self) -> DeclaredName {
        DeclaredName::new(&format!("poison_{}", self.suffix())).expect("a short name")
    }

    /// Its modifier, held for its profile's duration, its interval its profile's, which runs its
    /// action; a hit again renews its hold and keeps its clock, as `PoisonedBehavior` takes the
    /// sooner of its next damage and a whole interval on.
    pub(crate) fn modifier(self) -> ImportedModifier {
        let profile = self.profile;
        let ms = |ms: u64| Number::from(i64::try_from(ms).expect("a time of an `Int` of frames"));
        ImportedModifier {
            duration_ms: Some(ms(profile.duration_ms)),
            interval_ms: Some(ms(profile.interval_ms)),
            interval_action: Some(self.action_id()),
            ..ImportedModifier::default()
        }
    }

    /// The table of its interval's action: at the poisoned unit, its amount of `POISON`, which
    /// its armor takes as it took the hit's, as `PoisonedBehavior` deals again the damage the hit
    /// dealt.
    pub(crate) fn action(self) -> TomlTable {
        let keys = ActionKeys::new(Targeting::Unit(vec![FilterData::all()]));
        let mut table = keys.table(&IntervalActionData {});
        let amount = Number::Value(Scalar::Decimal(self.amount));
        let effect = DamageEffect::new(amount, DamageType::Poison, self.death);
        ListHook::OnResolve.insert(&mut table, effect.list());
        table
    }
}
