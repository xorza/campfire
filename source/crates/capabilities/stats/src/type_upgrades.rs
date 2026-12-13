use std::num::NonZeroU32;

use campfire_common::DeclaredName;
use campfire_declarations::{BookCx, BookError, BookPlace, ById, ByIdBuilder, PerId};
use campfire_names::{Filter, UnknownName};
use campfire_units::{Life, UnitTypes};
use campfire_values::{ModifierId, Named, PackageIndex, Share, TagSet, UnitType};

use crate::lifetime::Hold;
use crate::modifier_book::ModifierBook;
use crate::upgrades_data::UpgradesData;

/// A unit type's upgrades, as its `upgrades` names them (04-capabilities/stats.md, A unit type
/// takes modifiers by upgrades).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeUpgrades(pub Box<[TypeUpgrade]>);

/// One upgrade of a type: its test of triggers, the share of its unit's most life its life must
/// be at most, its conflicts, the tags its unit must pass, the modifier it gives and how long it
/// gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeUpgrade {
    pub test: UpgradeTest,
    pub below: Option<Share>,
    pub conflicts: Box<[ModifierId]>,
    pub when: Option<Filter>,
    pub modifier: ModifierId,
    pub lasts: UpgradeLasts,
}

/// Which modifiers a unit must hold for an upgrade of its type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpgradeTest {
    /// One of `triggers` from `sources` sources at the least; of no trigger, always met, as a
    /// test of nothing asks nothing (04-capabilities/stats.md, An upgrade of no trigger holds
    /// always).
    Any {
        triggers: Box<[ModifierId]>,
        sources: NonZeroU32,
    },
    /// Each of `triggers` from `sources` sources at the least.
    All {
        triggers: Box<[ModifierId]>,
        sources: NonZeroU32,
    },
}

/// How long an upgrade holds its modifier: while it is met, or for good once met, by the hold
/// `Kept` (04-capabilities/stats.md, An upgrade may stay).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpgradeLasts {
    WhileMet,
    ForGood,
}

impl UpgradeTest {
    /// The modifiers it tests its unit for.
    pub fn triggers(&self) -> &[ModifierId] {
        match self {
            Self::Any { triggers, .. } | Self::All { triggers, .. } => triggers,
        }
    }
}

impl UpgradeLasts {
    /// The hold its modifier takes.
    pub const fn hold(self) -> Hold {
        match self {
            Self::WhileMet => Hold::Upgrade,
            Self::ForGood => Hold::Kept,
        }
    }
}

impl TypeUpgrade {
    /// Whether a unit of `tags` and `life`, which holds each modifier from as many sources as
    /// `sources` says, a player's as one, meets it: its tags pass `when`, it passes its test, its
    /// life is at most its share, a unit of no life never, and it holds none of its conflicts
    /// (04-capabilities/stats.md, A trigger may need several sources).
    pub fn met(
        &self,
        tags: TagSet,
        life: Option<Life>,
        sources: impl Fn(ModifierId) -> u32,
    ) -> bool {
        let passed = match &self.test {
            UpgradeTest::Any {
                triggers,
                sources: least,
            } => {
                triggers.is_empty()
                    || triggers
                        .iter()
                        .any(|&trigger| sources(trigger) >= least.get())
            }
            UpgradeTest::All {
                triggers,
                sources: least,
            } => triggers
                .iter()
                .all(|&trigger| sources(trigger) >= least.get()),
        };
        let hurt = self
            .below
            .is_none_or(|share| life.is_some_and(|life| share.covers(life.current(), life.max())));
        self.when.is_none_or(|when| when.selects_tags(tags))
            && passed
            && hurt
            && !self.conflicts.iter().any(|&conflict| sources(conflict) > 0)
    }
}

impl TypeUpgrades {
    /// Whether an upgrade reads its unit's life, as one of a `below` does, so a change of the
    /// unit's life alone changes what it wants.
    pub fn reads_life(&self) -> bool {
        self.0.iter().any(|upgrade| upgrade.below.is_some())
    }

    /// Each conflict of an upgrade `modifier` triggers: what withholds the upgrade it buys, which
    /// a research of `modifier` is refused for, as Zero Hour's `CommandSetUpgrade` shows no other
    /// once one is bought (04-capabilities/production.md, A conflict holds back both of its sides).
    pub fn withholding(&self, modifier: ModifierId) -> impl Iterator<Item = ModifierId> + '_ {
        self.0
            .iter()
            .filter(move |upgrade| upgrade.test.triggers().contains(&modifier))
            .flat_map(|upgrade| upgrade.conflicts.iter().copied())
    }

    /// Each trigger of an upgrade that `modifier` conflicts with: what `modifier` withholds.
    pub fn withheld(&self, modifier: ModifierId) -> impl Iterator<Item = ModifierId> + '_ {
        self.0
            .iter()
            .filter(move |upgrade| upgrade.conflicts.contains(&modifier))
            .flat_map(|upgrade| upgrade.test.triggers().iter().copied())
    }

    /// The modifier of each upgrade that stays and that one of `purged` triggers, which a purge
    /// of it from the unit lets go of, as Zero Hour's `Object::removeUpgrade` resets each module
    /// the upgrade triggers (04-capabilities/stats.md, A purge of a trigger lets its upgrades run
    /// again).
    pub fn reset_by<'a>(
        &'a self,
        purged: &'a [ModifierId],
    ) -> impl Iterator<Item = ModifierId> + 'a {
        self.0
            .iter()
            .filter(|upgrade| upgrade.lasts == UpgradeLasts::ForGood)
            .filter(|upgrade| {
                (upgrade.test.triggers().iter()).any(|trigger| purged.contains(trigger))
            })
            .map(|upgrade| upgrade.modifier)
    }

    /// The upgrades of each unit type that stands with some, of modifiers and tags of its
    /// package; an error for a name the package does not have.
    pub fn book(cx: &BookCx<'_>) -> Result<ById<UnitType, Self>, BookError> {
        let modifiers = cx.book::<ModifierBook>()?;
        let tags = cx.fact::<UnitTypes>()?.tags();
        let mut upgrades = ByIdBuilder::default();
        for unit in cx.standing() {
            let Some(data) = unit.data.section::<UpgradesData>() else {
                continue;
            };
            let at = || BookPlace::UnitType(unit.place());
            let fail = |unknown| BookError::unknown(unit.package, at(), unknown);
            let named =
                |name: &DeclaredName| Self::modifier(modifiers, unit.package, name).map_err(fail);
            let mut entries = Vec::with_capacity(data.0.len());
            for entry in &data.0 {
                let when = entry
                    .when
                    .as_ref()
                    .map(|when| Filter::resolve(when.filter(), tags));
                let triggers = entry.triggers.iter().map(named).collect::<Result<_, _>>()?;
                let sources = entry.sources;
                let test = if entry.all {
                    UpgradeTest::All { triggers, sources }
                } else {
                    UpgradeTest::Any { triggers, sources }
                };
                entries.push(TypeUpgrade {
                    test,
                    below: entry.below,
                    conflicts: entry
                        .conflicts
                        .iter()
                        .map(named)
                        .collect::<Result<_, _>>()?,
                    when: when.transpose().map_err(fail)?,
                    modifier: named(&entry.modifier)?,
                    lasts: if entry.stays {
                        UpgradeLasts::ForGood
                    } else {
                        UpgradeLasts::WhileMet
                    },
                });
            }
            upgrades.set(unit.unit_type, Self(entries.into()));
        }
        Ok(upgrades.build())
    }

    /// The modifier `name` of `package`; an error for one it does not have.
    fn modifier(
        modifiers: &ModifierBook,
        package: PackageIndex,
        name: &DeclaredName,
    ) -> Result<ModifierId, UnknownName> {
        let named = modifiers.names().named((package, name.as_str()));
        named.ok_or_else(|| UnknownName::new(ModifierId::NAMES, name))
    }
}

impl PerId<UnitType> for TypeUpgrades {
    const SCRIPTS_ONLY: bool = false;
}

#[cfg(test)]
mod tests {
    use campfire_math::Num;
    use campfire_names::TagNames;

    use super::*;

    #[test]
    fn an_upgrade_is_met_by_any_trigger_or_all_by_no_conflict_and_by_its_tags() {
        // Modifiers 0, 1 and 2; the tag `constructing`, which a site holds.
        let mut names = TagNames::default();
        let constructing = names.names_mut().add("constructing");
        let [drill, walls, mines] = [0, 1, 2].map(ModifierId::new);
        let entry = |test: UpgradeTest, conflicts: &[ModifierId], when: Option<&str>| TypeUpgrade {
            test,
            below: None,
            conflicts: conflicts.into(),
            when: when.map(|text| Filter::parse(text, &names).unwrap()),
            modifier: ModifierId::new(9),
            lasts: UpgradeLasts::WhileMet,
        };
        let one = NonZeroU32::MIN;
        let any = |triggers: &[ModifierId]| UpgradeTest::Any {
            triggers: triggers.into(),
            sources: one,
        };
        let all = |triggers: &[ModifierId]| UpgradeTest::All {
            triggers: triggers.into(),
            sources: one,
        };
        let none = TagSet::NONE;
        let site = none.with(constructing);
        let holding = |held: &[ModifierId]| {
            let held = held.to_vec();
            move |modifier| u32::from(held.contains(&modifier))
        };
        let either = entry(any(&[drill, walls]), &[], None);
        let both = entry(all(&[drill, walls]), &[], None);
        let unmined = entry(any(&[drill]), &[mines], None);
        let built = entry(any(&[drill]), &[], Some("all:!constructing"));
        // Any trigger: one of them, not none.
        assert!(either.met(none, None, holding(&[walls])));
        assert!(!either.met(none, None, holding(&[mines])));
        // All: both, not one.
        assert!(both.met(none, None, holding(&[drill, walls])));
        assert!(!both.met(none, None, holding(&[drill])));
        // Of no trigger, any and all are met always, whatever the unit holds.
        for held in [&[][..], &[drill, walls, mines]] {
            assert!(entry(any(&[]), &[], None).met(none, None, holding(held)));
            assert!(entry(all(&[]), &[], None).met(none, None, holding(held)));
        }
        // Of two sources: met by the drill from two, not from one, and either trigger counts
        // apart, so a drill and the walls from one each meet neither.
        let twice = |all_of: bool| {
            let triggers = [drill, walls].into();
            let sources = NonZeroU32::new(2).unwrap();
            let test = if all_of {
                UpgradeTest::All { triggers, sources }
            } else {
                UpgradeTest::Any { triggers, sources }
            };
            entry(test, &[], None)
        };
        let from = |drills: u32, walls_from: u32| {
            move |modifier| {
                if modifier == drill {
                    drills
                } else if modifier == walls {
                    walls_from
                } else {
                    0
                }
            }
        };
        assert!(twice(false).met(none, None, from(2, 0)));
        assert!(!twice(false).met(none, None, from(1, 1)));
        assert!(twice(true).met(none, None, from(2, 3)));
        assert!(!twice(true).met(none, None, from(2, 1)));
        // A conflict held refuses what its trigger meets.
        assert!(unmined.met(none, None, holding(&[drill])));
        assert!(!unmined.met(none, None, holding(&[drill, mines])));
        // `when`: a site's tag refuses it, a complete unit's lack of it passes.
        assert!(
            built.met(none, None, holding(&[drill])) && !built.met(site, None, holding(&[drill]))
        );
        // An entry of `below`, a test of its unit's life: of no trigger, met at 35 of 100 life,
        // at most 0.35, not at 36, nor by a unit of no life; of a trigger, met at 35 only while
        // it holds the trigger too.
        let share = Share::billionths(350_000_000).unwrap();
        let hurt = TypeUpgrade {
            below: Some(share),
            ..entry(any(&[]), &[], None)
        };
        let life = |current: i64| Some(Life::full(Num::int(100)).spent(Num::int(100 - current)));
        assert!(hurt.met(none, life(35), holding(&[])));
        assert!(!hurt.met(none, life(36), holding(&[])));
        assert!(!hurt.met(none, None, holding(&[])));
        let hurt_drilled = TypeUpgrade {
            below: Some(share),
            ..entry(any(&[drill]), &[], None)
        };
        assert!(hurt_drilled.met(none, life(35), holding(&[drill])));
        assert!(!hurt_drilled.met(none, life(35), holding(&[])));
        assert!(!hurt_drilled.met(none, life(36), holding(&[drill])));
        // Its conflicts withhold what its triggers buy, and an entry of `below` reads life.
        let upgrades = TypeUpgrades([unmined.clone(), both.clone(), hurt].into());
        assert!(upgrades.reads_life());
        assert!(!TypeUpgrades([either].into()).reads_life());
        assert_eq!(upgrades.withholding(drill).collect::<Vec<_>>(), [mines]);
        assert_eq!(upgrades.withholding(walls).count(), 0);
        assert_eq!(upgrades.withheld(mines).collect::<Vec<_>>(), [drill]);
        assert_eq!(upgrades.withheld(drill).count(), 0);
        // A purge of a trigger resets the upgrades that stay of it alone: the walls or the drill
        // reset the staying entry of both, modifier 7, not the unmined entry, which holds while
        // met, and the mines, a conflict, nothing.
        let kept = TypeUpgrade {
            modifier: ModifierId::new(7),
            lasts: UpgradeLasts::ForGood,
            ..both
        };
        let upgrades = TypeUpgrades([unmined, kept].into());
        assert_eq!(
            upgrades.reset_by(&[walls]).collect::<Vec<_>>(),
            [ModifierId::new(7)]
        );
        assert_eq!(
            upgrades.reset_by(&[mines, drill]).collect::<Vec<_>>(),
            [ModifierId::new(7)]
        );
        assert_eq!(upgrades.reset_by(&[mines]).count(), 0);
        assert_eq!(UpgradeLasts::ForGood.hold(), Hold::Kept);
        assert_eq!(UpgradeLasts::WhileMet.hold(), Hold::Upgrade);
    }
}
