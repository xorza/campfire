use std::num::NonZeroU32;

use campfire_common::DeclaredName;
use campfire_stats::{HeldSources, UpgradeData, UpgradesData};
use campfire_values::{FilterData, FilterTag, Number, RelationSet};

use crate::zero_hour::error::{NameError, ZeroHourError};
use crate::zero_hour::format::game_float;
use crate::zero_hour::format::ini::game_data_ini::MoraleRates;
use crate::zero_hour::format::ini::object_ini::ini_horde::IniHorde;
use crate::zero_hour::format::ini::object_ini::object_kinds::ObjectKinds;
use crate::zero_hour::loss::dropped::Dropped;
use crate::zero_hour::loss::upgrade_drop_cause::UpgradeDropCause;
use crate::zero_hour::modifiers::imported_modifier::{ImportedAura, ImportedModifier};
use crate::zero_hour::modifiers::mode_modifiers::{ModifierClash, ModifierSource};
use crate::zero_hour::rules::import_name::ImportName;
use crate::zero_hour::rules::rules_names::RulesNames;
use crate::zero_hour::rules::type_name::TypeName;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::types::import_names::{NamedType, ProjectileNames};
use crate::zero_hour::types::stores::Stores;

/// Zero Hour's hordes as auras (weapon-sets.md, A horde is auras; weapon-sets.md, Nationalism is
/// the release game's; weapon-sets.md, The horde's bonuses are one stat). It gives each type of a
/// `HordeUpdate` the entries of its horde as additions: the aura of its presence, always; its
/// true membership, by the presence of `Count − 1` others; the horde's bonus, by a true member's
/// reach; and, under `AllowedNationalism`, Nationalism's and Fanaticism's bonuses, by its
/// player's upgrades. It gives the mode the modifiers of each count, which the types that count
/// alike share, and of the bonuses, and writes the hordes it drops, by their object's name, to
/// the losses.
#[derive(Debug)]
pub(crate) struct HordeImport;

/// What a member counts toward its horde: those within `radius` that `affects` takes, and,
/// under `ExactMatch`, of its own type alone, `exact`; and how far a true member among them lends
/// it the horde, `reach`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct HordeCount {
    radius: Number,
    reach: Number,
    affects: FilterData,
    exact: Option<TypeName>,
}

/// The modifiers of a count, by their names: the aura of a member's presence, the presence it
/// holds on those it reaches, a true member's aura, and the reach of a true member it holds on
/// them.
#[derive(Debug, Clone, PartialEq, Eq)]
struct CountNames {
    aura: DeclaredName,
    presence: DeclaredName,
    true_member: DeclaredName,
    reach: DeclaredName,
}

/// The names of the bonuses every horde shares: the horde's, Nationalism's and Fanaticism's, and
/// the player's upgrades that give the last two.
#[derive(Debug, Clone)]
struct MoraleNames {
    horde: DeclaredName,
    nationalism: DeclaredName,
    fanaticism: DeclaredName,
    nationalism_upgrade: DeclaredName,
    fanaticism_upgrade: DeclaredName,
}

impl HordeImport {
    /// Converts the hordes of the types of `names`, the objects of `rules`, each type's entries
    /// given it, after those it holds, in the additions of `stores`, and each modifier in its
    /// modifiers; the types that count alike share their count's modifiers, named after the
    /// first. An error for a bonus of the game data that no `Num` holds, a name past the bytes a
    /// declared name holds, or a modifier's name another stage gave.
    pub(crate) fn convert(
        rules: &ZeroHourRules,
        names: &ProjectileNames<'_>,
        stores: &mut Stores,
    ) -> Result<(), ZeroHourError> {
        let morale = MoraleNames::new()?;
        let mut counts: Vec<(HordeCount, CountNames)> = Vec::new();
        for NamedType {
            name,
            object,
            imported,
        } in names.types()
        {
            let Some(horde) = object.horde() else {
                continue;
            };
            if imported.is_projectile() {
                continue;
            }
            let Some(count) = HordeCount::of(horde, name, &rules.names) else {
                stores
                    .losses
                    .drop(Dropped::of(&object.name, UpgradeDropCause::Horde));
                continue;
            };
            let held = counts.iter().position(|(held, _)| *held == count);
            let at = if let Some(at) = held {
                at
            } else {
                let named = CountNames::of(name)?;
                for (name, modifier) in count.modifiers(&named) {
                    (stores.modifiers).insert(ModifierSource::Horde, name, modifier)?;
                }
                counts.push((count, named));
                counts.len() - 1
            };
            let entries = Self::entries(horde, &counts[at].1, &morale);
            let upgrades = &mut stores.additions.type_mut(name).upgrades;
            let held = &mut upgrades.get_or_insert_with(|| UpgradesData(Vec::new())).0;
            held.extend(entries);
        }
        if !counts.is_empty() {
            let bonuses = morale.modifiers(&rules.game_data.morale_rates, &rules.names)?;
            Self::give(bonuses, &morale, stores)?;
        }
        Ok(())
    }

    /// The entries of a member of `horde`, of its count's `names`: the aura of its presence,
    /// always; its true membership, by its count's presence from `Count − 1` sources, or always
    /// for a horde of at most one, as `HordeUpdate::update` compares its count to `Count − 1`;
    /// the horde's bonus while a true member reaches it, itself among them; and, under
    /// `AllowedNationalism`, Nationalism's bonus by its upgrade, and Fanaticism's by both, as
    /// `evaluateNationalismBonusClassic` gives them, in the horde or not.
    fn entries(horde: &IniHorde, names: &CountNames, morale: &MoraleNames) -> Vec<UpgradeData> {
        let entry = |triggers: Vec<DeclaredName>, sources, modifier: &DeclaredName| UpgradeData {
            triggers,
            all: false,
            sources,
            conflicts: Vec::new(),
            when: None,
            modifier: modifier.clone(),
        };
        let one = NonZeroU32::MIN;
        let others = u32::try_from(horde.count.saturating_sub(1))
            .ok()
            .and_then(NonZeroU32::new);
        let true_member = match others {
            Some(others) => entry(vec![names.presence.clone()], others, &names.true_member),
            None => entry(Vec::new(), one, &names.true_member),
        };
        let mut entries = vec![
            entry(Vec::new(), one, &names.aura),
            true_member,
            entry(vec![names.reach.clone()], one, &morale.horde),
        ];
        if horde.nationalism {
            let nationalism = morale.nationalism_upgrade.clone();
            let both = vec![nationalism.clone(), morale.fanaticism_upgrade.clone()];
            entries.push(entry(vec![nationalism], one, &morale.nationalism));
            entries.push(UpgradeData {
                all: true,
                ..entry(both, one, &morale.fanaticism)
            });
        }
        entries
    }

    /// Gives the mode the bonuses `bonuses` and the upgrades of `morale` that Nationalism and
    /// Fanaticism take, each of nothing of its own, as the upgrades' stage gives one.
    fn give(
        bonuses: [(DeclaredName, ImportedModifier); 3],
        morale: &MoraleNames,
        stores: &mut Stores,
    ) -> Result<(), ModifierClash> {
        for upgrade in [&morale.nationalism_upgrade, &morale.fanaticism_upgrade] {
            let nothing = ImportedModifier::default();
            (stores.modifiers).insert(ModifierSource::Upgrade, upgrade.clone(), nothing)?;
        }
        for (name, modifier) in bonuses {
            (stores.modifiers).insert(ModifierSource::Horde, name, modifier)?;
        }
        Ok(())
    }
}

impl HordeCount {
    /// What `horde`, of the type `name`, counts, by the tags of `names`: the allies, or all under
    /// `AlliesOnly = No`, of every kind of its `KindOf`, as `isKindOfMulti` tests a mask, within
    /// its radius, and, as a member looks for a true member among those it counts, within the
    /// nearer of its radius and its `RubOffRadius` for the true member's reach; none for a
    /// `KindOf` of a kind the import does not read or of no tag, or a radius no `Num` holds.
    fn of(horde: &IniHorde, name: &TypeName, names: &RulesNames) -> Option<Self> {
        if horde.kinds.unread {
            return None;
        }
        let tags = names.kind_tags();
        let tagged = ObjectKinds::of(&tags.map(|(kind, _)| kind));
        let kinds = horde.kinds.kinds;
        if kinds.intersection(tagged) != kinds {
            return None;
        }
        let num = |value: f32| game_float::to_num(value).ok().map(Number::from);
        let affects = FilterData {
            relations: if horde.allies_only {
                RelationSet::Allies
            } else {
                RelationSet::All
            },
            tags: (tags.iter())
                .filter(|(kind, _)| kinds.holds(*kind))
                .map(|(_, tag)| FilterTag {
                    name: (*tag).clone(),
                    negated: false,
                })
                .collect(),
        };
        Some(Self {
            radius: num(horde.radius)?,
            reach: num(horde.radius.min(horde.rub_off))?,
            affects,
            exact: horde.exact.then(|| name.clone()),
        })
    }

    /// The modifiers of the count, of `names`: the aura of a member's presence on those it
    /// counts, sparing itself, as a member counts no more than the others; the presence, held from
    /// each source; a true member's aura of its reach, on itself too; and its reach, held from one
    /// source.
    fn modifiers(&self, names: &CountNames) -> [(DeclaredName, ImportedModifier); 4] {
        let aura = |radius: &Number, spares_source, modifier: &DeclaredName| ImportedModifier {
            aura: Some(ImportedAura {
                radius: radius.clone(),
                affects: self.affects.clone(),
                spares_source,
                modifier: modifier.clone(),
            }),
            ..ImportedModifier::default()
        };
        [
            (
                names.aura.clone(),
                aura(&self.radius, true, &names.presence),
            ),
            (names.presence.clone(), ImportedModifier::default()),
            (
                names.true_member.clone(),
                aura(&self.reach, false, &names.reach),
            ),
            (
                names.reach.clone(),
                ImportedModifier {
                    held_sources: Some(HeldSources::One),
                    ..ImportedModifier::default()
                },
            ),
        ]
    }
}

impl CountNames {
    /// The names of a count's modifiers, of its first member's type `first`.
    fn of(first: &TypeName) -> Result<Self, NameError> {
        let name =
            |suffix: &str| ImportName::of(first.declared().as_str().as_bytes()).suffixed(suffix);
        Ok(Self {
            aura: name("horde")?,
            presence: name("horde_presence")?,
            true_member: name("horde_true")?,
            reach: name("horde_reach")?,
        })
    }
}

impl MoraleNames {
    /// The bonuses' names, and the upgrades of `Upgrade_Nationalism` and `Upgrade_Fanaticism`,
    /// which the game names in its code (`AIUpdateInterface::hasNationalism`).
    fn new() -> Result<Self, NameError> {
        let name = |name: &str| ImportName::latin(name).declared();
        Ok(Self {
            horde: name("horde")?,
            nationalism: name("nationalism")?,
            fanaticism: name("fanaticism")?,
            nationalism_upgrade: name("Upgrade_Nationalism")?,
            fanaticism_upgrade: name("Upgrade_Fanaticism")?,
        })
    }

    /// The bonuses, each of what it adds to the horde's rate of fire, its bonus of `rates` less 1,
    /// as `WeaponBonusSet::appendBonuses` sums them; an error for a bonus no `Num` holds.
    fn modifiers(
        &self,
        rates: &MoraleRates,
        names: &RulesNames,
    ) -> Result<[(DeclaredName, ImportedModifier); 3], ZeroHourError> {
        let bonus = |rate: f32| {
            let added = game_float::to_num(rate - 1.0).map_err(|_| ZeroHourError::Morale)?;
            Ok::<_, ZeroHourError>(ImportedModifier::adding([(
                names.horde_rate.clone(),
                Number::from(added),
            )]))
        };
        Ok([
            (self.horde.clone(), bonus(rates.horde)?),
            (self.nationalism.clone(), bonus(rates.nationalism)?),
            (self.fanaticism.clone(), bonus(rates.fanaticism)?),
        ])
    }
}

#[cfg(test)]
mod tests;
