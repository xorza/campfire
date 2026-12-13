use std::collections::BTreeMap;

use bevy_ecs::entity::Entity;
use bevy_ecs::resource::Resource;
use bevy_ecs::world::World;
use campfire_common::DeclaredName;
use campfire_declarations::{
    Book, BookCx, BookError, BookPlace, ById, ByIdBuilder, NamesListError,
};
use campfire_math::Num;
use campfire_names::{Filter, MatchNames, UnknownName};
use campfire_units::UnitTypes;
use campfire_values::{DamageKind, NameId, Named, Names, TagSet, UnitTags, UnitType};

use crate::Combat;
use crate::armor::{Armor, ArmorId, ArmorShare};
use crate::combat_data::CombatData;
use crate::mode_combat_data::ModeCombatData;
use crate::type_armor::{TaggedArmor, TypeArmor};

/// The mode's armors as one table, a row of a share for each of its damage kinds for each armor,
/// and each unit type's armors as rows of it (04-capabilities/combat.md, Armor by damage kind;
/// 04-capabilities/combat.md, Armor by tags). Package data, not state.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq)]
#[component(immutable)]
pub struct ArmorBook {
    /// The mode's damage kinds, as many as a row holds shares.
    kinds: usize,
    /// The armors it holds, which a row of no kind does not show.
    armors: usize,
    /// Each armor's row, in the order of the ids.
    shares: Vec<Num>,
    types: ById<UnitType, TypeArmor>,
}

/// Why an armor is no row of its book.
#[derive(Debug, Clone, PartialEq, Eq)]
enum ArmorRowError {
    /// A damage kind the mode does not declare.
    Unknown(UnknownName),
    /// More armors than their ids count.
    TooMany,
}

impl ArmorBook {
    /// The armors of the mode by name, and of each unit type with one, a projectile type's among
    /// them (04-capabilities/actions.md, A projectile type may have life), each tagged
    /// one by its test of the types' tags; an error for an armor, a damage kind or a tag the mode
    /// does not declare, and for more armors than their ids count.
    pub fn build(cx: &BookCx<'_>) -> Result<Self, BookError> {
        let none = ModeCombatData::default();
        let data = cx.mode_section::<ModeCombatData>().unwrap_or(&none);
        let kinds = cx.names_if::<DamageKind>()?;
        let no_kinds = Names::default();
        let kinds = kinds.map_or(&no_kinds, |kinds| &**kinds);
        let mut book = Self {
            kinds: kinds.len(),
            ..Self::default()
        };
        let mut ids = BTreeMap::new();
        for (name, shares) in &data.armors {
            let id = book.push(shares, kinds).map_err(|error| match error {
                ArmorRowError::Unknown(name) => Combat::unknown(name),
                ArmorRowError::TooMany => Combat::mode_error(NamesListError::TooMany),
            })?;
            ids.insert(name, id);
        }
        let tags = cx.fact::<UnitTypes>()?.tags();
        let mut types = ByIdBuilder::default();
        for unit in cx.types() {
            let Some(combat) = unit.data.section::<CombatData>() else {
                continue;
            };
            if combat.armor.is_none() && combat.armors.is_empty() {
                continue;
            }
            let fail = |unknown| {
                BookError::unknown(unit.package, BookPlace::UnitType(unit.place()), unknown)
            };
            let named = |name: &DeclaredName| {
                let armor = ids.get(name).copied();
                armor.ok_or_else(|| fail(UnknownName::new(Armor::NAMES, name)))
            };
            let tagged = combat.armors.iter().map(|tagged| {
                Ok(TaggedArmor {
                    when: Filter::resolve(tagged.when.filter(), tags).map_err(fail)?,
                    armor: named(&tagged.armor)?,
                })
            });
            let armor = TypeArmor {
                armor: combat.armor.as_ref().map(named).transpose()?,
                armors: tagged.collect::<Result<_, BookError>>()?,
            };
            types.set(unit.unit_type, armor);
        }
        book.types = types.build();
        Ok(book)
    }

    /// Adds the armor of `shares`, by the damage kinds of `kinds`, the book's, as its next row:
    /// the whole of a kind it does not name; its id.
    fn push(
        &mut self,
        shares: &BTreeMap<DeclaredName, ArmorShare>,
        kinds: &Names<DamageKind>,
    ) -> Result<ArmorId, ArmorRowError> {
        debug_assert_eq!(self.kinds, kinds.len(), "a row holds a share a kind");
        let id = ArmorId::of_row(self.armors).ok_or(ArmorRowError::TooMany)?;
        let start = self.shares.len();
        self.shares.resize(start + self.kinds, Num::ONE);
        for (kind, share) in shares {
            let Some(kind) = kinds.named(kind.as_str()) else {
                self.shares.truncate(start);
                let unknown = UnknownName::new(DamageKind::NAMES, kind);
                return Err(ArmorRowError::Unknown(unknown));
            };
            self.shares[start + kind.index()] = share.get();
        }
        self.armors += 1;
        Ok(id)
    }

    /// The armor a unit of `unit_type` and `tags` takes damage through; none takes the whole.
    pub fn of(&self, unit_type: UnitType, tags: TagSet) -> Option<Armor<'_>> {
        let armor = self.types.get(unit_type)?.of(tags)?;
        Some(self.row(armor))
    }

    /// The armors of `unit_type`, if it has some.
    pub fn of_type(&self, unit_type: UnitType) -> Option<&TypeArmor> {
        self.types.get(unit_type)
    }

    /// The armor the unit `entity` of `world` takes damage through, by its type and its tags;
    /// none takes the whole.
    pub(crate) fn of_unit(world: &World, entity: Entity) -> Option<Armor<'_>> {
        let unit_type = world.get::<UnitType>(entity)?;
        let tags = world.get::<UnitTags>(entity);
        let tags = tags.map_or(TagSet::NONE, |tags| tags.tags);
        world.get_resource::<Self>()?.of(*unit_type, tags)
    }

    fn row(&self, armor: ArmorId) -> Armor<'_> {
        let start = armor.row() * self.kinds;
        Armor::new(&self.shares[start..start + self.kinds])
    }
}

impl Book for ArmorBook {
    const SCRIPTS_ONLY: bool = false;

    fn share(&self, _: &mut MatchNames) {}
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use std::collections::BTreeMap;

    use campfire_common::DeclaredName;
    use campfire_values::{DamageKind, Names, UnitType};

    use crate::armor::ArmorShare;
    use crate::armor_book::ArmorBook;
    use crate::type_armor::TypeArmor;

    impl ArmorBook {
        /// A book of no armor, of the damage kinds `kinds`.
        pub fn of_kinds(kinds: &Names<DamageKind>) -> Self {
            Self {
                kinds: kinds.len(),
                ..Self::default()
            }
        }

        /// Gives `unit_type` an armor of `shares`, by the damage kinds `kinds`, the book's or, of
        /// a book that holds no armor yet, its kinds from here on, as the one armor it takes
        /// damage through.
        pub fn give(
            &mut self,
            unit_type: UnitType,
            shares: &BTreeMap<DeclaredName, ArmorShare>,
            kinds: &Names<DamageKind>,
        ) {
            if self.armors == 0 {
                self.kinds = kinds.len();
            }
            let armor = self.push(shares, kinds).expect("a test's armor is a row");
            let armor = TypeArmor {
                armor: Some(armor),
                armors: Box::new([]),
            };
            self.types.set(unit_type, armor);
        }
    }
}

#[cfg(test)]
mod tests {
    use campfire_codec::Toml;
    use campfire_names::TagNames;
    use serde::Deserialize;

    use super::*;

    #[derive(Debug, Deserialize)]
    struct File {
        armor: BTreeMap<DeclaredName, ArmorShare>,
    }

    fn read(text: &str) -> BTreeMap<DeclaredName, ArmorShare> {
        Toml::parse::<File>(text).unwrap().armor
    }

    #[test]
    fn a_book_holds_a_row_for_each_armor_and_gives_a_type_the_row_it_names() {
        // Three kinds, and two armors: the second's row follows the first's, each the whole of
        // a kind it does not name.
        let kinds: Names<DamageKind> = Names::unique(["small_arms", "crush", "explosion"]);
        let mut book = ArmorBook::of_kinds(&kinds);
        let plate = book.push(
            &read(r#"armor = { small_arms = "0.5", crush = "2" }"#),
            &kinds,
        );
        let cloth = book.push(&read(r#"armor = { explosion = "0" }"#), &kinds);
        let [plate, cloth] = [plate, cloth].map(Result::unwrap);
        assert_eq!(
            [plate, cloth],
            [0, 1].map(|row| ArmorId::of_row(row).unwrap())
        );
        let half = Num::ONE / Num::int(2);
        let rows = [half, Num::int(2), Num::ONE, Num::ONE, Num::ONE, Num::ZERO];
        assert_eq!(book.shares, rows);
        // A kind the mode does not declare is refused, and leaves no part of a row.
        let stranger = book.push(&read(r#"armor = { crush = "0", laser = "0" }"#), &kinds);
        let laser = DeclaredName::new("laser").unwrap();
        let unknown = UnknownName::new(DamageKind::NAMES, &laser);
        assert_eq!(stranger, Err(ArmorRowError::Unknown(unknown)));
        assert_eq!((book.armors, book.shares.len()), (2, 6));
        // Two types of one armor hold one id, and a type takes damage through the first of its
        // tagged armors its tags pass, else its own; a type of none takes the whole.
        let [tank, truck, bare] = [0, 1, 2].map(UnitType::new);
        let mut tags = TagNames::default();
        let tag = tags.names_mut().add("worn");
        let tagged = TaggedArmor {
            when: Filter::parse("all:worn", &tags).unwrap(),
            armor: cloth,
        };
        let mut types = ByIdBuilder::default();
        for (unit_type, armors) in [(tank, vec![tagged]), (truck, vec![])] {
            let armor = TypeArmor {
                armor: Some(plate),
                armors: armors.into(),
            };
            types.set(unit_type, armor);
        }
        book.types = types.build();
        let own = [tank, truck].map(|unit_type| book.of_type(unit_type).unwrap().armor);
        assert_eq!(own, [Some(plate); 2]);
        let [arms, _, explosion] = [0, 1, 2].map(DamageKind::new);
        let four = Num::int(4);
        let plain = book.of(tank, TagSet::NONE).unwrap();
        assert_eq!(
            [plain.take(arms, four), plain.take(explosion, four)],
            [Num::int(2), four]
        );
        let wearing = book.of(tank, TagSet::NONE.with(tag)).unwrap();
        assert_eq!(
            [wearing.take(arms, four), wearing.take(explosion, four)],
            [four, Num::ZERO]
        );
        assert!(wearing.spares(explosion) && !plain.spares(explosion));
        assert_eq!(book.of(truck, TagSet::NONE.with(tag)), Some(plain));
        assert_eq!(book.of(bare, TagSet::NONE), None);
    }

    #[test]
    fn a_book_holds_as_many_armors_as_their_ids_count() {
        // 65 536 armors, of no kind, fill the ids; one more is refused and leaves the book as it
        // was.
        let kinds = Names::default();
        let mut book = ArmorBook::of_kinds(&kinds);
        let none = BTreeMap::new();
        for id in 0..=usize::from(u16::MAX) {
            assert_eq!(book.push(&none, &kinds), Ok(ArmorId::of_row(id).unwrap()));
        }
        assert_eq!(book.push(&none, &kinds), Err(ArmorRowError::TooMany));
        assert_eq!(book.armors, 65_536);
    }
}
