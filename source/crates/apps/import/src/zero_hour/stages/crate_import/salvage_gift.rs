use campfire_common::DeclaredName;
use campfire_math::Num;
use campfire_values::{FilterTag, Number, TagFilterData};

use crate::zero_hour::format::ini::object_ini::set_condition::{SetCondition, SetKind};
use crate::zero_hour::rules::rules_names::RulesNames;
use crate::zero_hour::stages::crate_import::crate_effect::{CrateEffect, CrateOutcome, EffectCase};

/// A salvage crate's gift, its numbers checked: its chances of a weapon's and a level's rise,
/// none for a rise of no draw, and the least and the most money it pays.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct SalvageGift {
    pub(super) weapon_chance: Option<Num>,
    pub(super) level_chance: Option<Num>,
    pub(super) money: [u32; 2],
}

impl SalvageGift {
    /// The set conditions of its first and second levels, whose tags its modifiers give.
    pub(super) const CONDITIONS: [SetCondition; 2] =
        [SetCondition::CrateUpgradeOne, SetCondition::CrateUpgradeTwo];

    /// The names of the modifiers of its first and second levels (09-zero-hour.md, The salvage
    /// crate is a list).
    pub(super) fn levels() -> [DeclaredName; 2] {
        ["crate_upgrade_one", "crate_upgrade_two"]
            .map(|name| DeclaredName::new(name).expect("a modifier's name"))
    }

    /// Its list (`SalvageCrateCollide::executeCrateBehavior`), one `first` of the cases that hold
    /// in order: an armor salvager at its first level rises to its second, purging the first, and
    /// one at none to its first, with no draw; a weapon salvager the same, on its weapon's chance;
    /// a trainable unit below heroic gains a level on `track`, on its level's chance, a case none
    /// of no track; else its player takes its money, from its least to its most, both included.
    /// Its tags are those of `names`.
    pub(super) fn list(
        &self,
        track: Option<&DeclaredName>,
        names: &RulesNames,
    ) -> Vec<CrateEffect> {
        let tag = |name: &DeclaredName, negated| FilterTag {
            name: name.clone(),
            negated,
        };
        let [one, two] =
            Self::CONDITIONS.map(|condition| names.set_condition(SetKind::Weapon, condition));
        let [first, second] = Self::levels();
        let rise = |salvager: &DeclaredName, chance: Option<Num>| {
            let chance = chance.map(Number::from);
            let to_second = EffectCase {
                when: Some(TagFilterData::new([tag(salvager, false), tag(one, false)])),
                chance: chance.clone(),
                then: vec![
                    CrateEffect::on_source(CrateOutcome::Purge { tag: one.clone() }),
                    CrateEffect::on_source(CrateOutcome::Modifier { id: second.clone() }),
                ],
            };
            let to_first = EffectCase {
                when: Some(TagFilterData::new([
                    tag(salvager, false),
                    tag(one, true),
                    tag(two, true),
                ])),
                chance,
                then: vec![CrateEffect::on_source(CrateOutcome::Modifier {
                    id: first.clone(),
                })],
            };
            [to_second, to_first]
        };
        let mut cases: Vec<EffectCase> = rise(&names.armor_salvager, None)
            .into_iter()
            .chain(rise(&names.weapon_salvager, self.weapon_chance))
            .collect();
        if let Some(track) = track {
            let heroic = names.set_condition(SetKind::Weapon, SetCondition::Hero);
            cases.push(EffectCase {
                when: Some(TagFilterData::new([
                    tag(&names.trainable, false),
                    tag(heroic, true),
                ])),
                chance: self.level_chance.map(Number::from),
                then: vec![CrateEffect::on_source(CrateOutcome::level(track))],
            });
        }
        let [least, most] = self.money;
        let amount = |amount: u32| Number::from(i64::from(amount));
        cases.push(EffectCase {
            when: None,
            chance: None,
            then: vec![CrateEffect::on_source(CrateOutcome::Resource {
                name: names.money.clone(),
                amount: amount(least),
                amount_max: (most > least).then(|| amount(most)),
            })],
        });
        vec![CrateEffect::on_source(CrateOutcome::First(cases))]
    }
}
