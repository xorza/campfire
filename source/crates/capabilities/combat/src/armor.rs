use campfire_math::{Num, Rounding};
use campfire_values::{Article, DamageKind, NameId, NameKind, NameScope, Named};
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// An armor, a row of its book: the share of each damage kind's damage a unit of it takes, by
/// kind, the whole of a kind it does not name, as Warcraft III's table of attack and armor types
/// holds it (04-capabilities/combat.md, Armor by damage kind).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Armor<'a>(&'a [Num]);

/// An armor of a book: the place of its row, which its book alone gives, so it is one of that
/// book's rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArmorId(u16);

impl ArmorId {
    /// The id of the row at `row`; none past the rows the ids count.
    pub(crate) fn of_row(row: usize) -> Option<Self> {
        u16::try_from(row).ok().map(Self)
    }

    pub(crate) fn row(self) -> usize {
        usize::from(self.0)
    }
}

/// A share of damage an armor takes, as data writes it: a number at least 0, of any size, as a
/// 200 % weakness is 2.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArmorShare(Num);

impl<'a> Armor<'a> {
    /// The armor of `shares`, one for each of its mode's damage kinds.
    pub(crate) const fn new(shares: &'a [Num]) -> Self {
        Self(shares)
    }

    /// What a unit of it takes of `amount` of `kind`, a kind of the mode it was resolved by: the
    /// amount times its share, exactly, rounded down; a product past the range of numbers is past
    /// any life, and takes the most there is.
    pub fn take(self, kind: DamageKind, amount: Num) -> Num {
        let share = self.0[kind.index()];
        amount
            .checked_mul_div(share, Num::ONE, Rounding::Floor)
            .unwrap_or(Num::MAX)
    }

    /// Whether a unit of it takes none of `kind`'s damage, its share 0, so no weapon of the kind
    /// attacks it (04-capabilities/combat.md, Combat chooses the weapon).
    pub fn spares(self, kind: DamageKind) -> bool {
        self.0[kind.index()] == Num::ZERO
    }
}

impl ArmorShare {
    /// The share `share`; none below 0.
    pub fn new(share: Num) -> Option<Self> {
        (share >= Num::ZERO).then_some(Self(share))
    }

    pub(crate) const fn get(self) -> Num {
        self.0
    }
}

/// As its number, which `Deserialize` reads.
impl Serialize for ArmorShare {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(serializer)
    }
}

/// A package is untrusted, so a share below 0, which would heal by damage, fails to read.
impl<'de> Deserialize<'de> for ArmorShare {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let share = Num::deserialize(deserializer)?;
        Self::new(share).ok_or_else(|| D::Error::custom("an armor's share is at least 0"))
    }
}

impl Named for Armor<'_> {
    const NAMES: NameKind = NameKind::new("armor", Article::An, NameScope::Match);
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use campfire_codec::Toml;
    use campfire_common::DeclaredName;

    use super::*;

    #[test]
    fn an_armor_takes_each_kind_at_its_share_rounded_down() {
        // Shares of 0.5, 2 and 1 for the three kinds: 5 at 0.5 are 2.5, at 2 are 10, at 1 whole.
        let shares = [Num::ONE / Num::int(2), Num::int(2), Num::ONE];
        let armor = Armor::new(&shares);
        let [arms, crush, explosion] = [0, 1, 2].map(DamageKind::new);
        let five = Num::int(5);
        assert_eq!(armor.take(arms, five), Num::int(5) / Num::int(2));
        assert_eq!(armor.take(crush, five), Num::int(10));
        assert_eq!(armor.take(explosion, five), five);
        // The least amount at 0.5 is half a step, rounded down to 0; the most at 2 is past the
        // range, and takes the most there is.
        assert_eq!(armor.take(arms, Num::EPSILON), Num::ZERO);
        assert_eq!(armor.take(crush, Num::MAX), Num::MAX);
        // It spares a kind only at a share of 0.
        let none = [Num::ZERO, Num::EPSILON];
        let spared = [0, 1].map(|kind| Armor::new(&none).spares(DamageKind::new(kind)));
        assert_eq!(spared, [true, false]);
        // A share below 0 does not read.
        let read = Toml::parse::<BTreeMap<DeclaredName, ArmorShare>>;
        assert_eq!(read(r#"crush = "0.5""#).unwrap().len(), 1);
        let refused = read(r#"crush = "-0.5""#).unwrap_err();
        assert_eq!(refused.message(), "an armor's share is at least 0");
    }
}
