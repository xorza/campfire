use campfire_common::{DeclaredName, EnumAll};

use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;

/// Zero Hour's death types, in the order of `TheDeathNames`, each the mode's death kind of its
/// name in lowercase (04-capabilities/combat.md, A death has a kind).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, EnumAll)]
pub(crate) enum DeathType {
    Normal,
    None,
    Crushed,
    Burned,
    Exploded,
    Poisoned,
    Toppled,
    Flooded,
    Suicided,
    Lasered,
    Detonated,
    Splatted,
    PoisonedBeta,
    Extra2,
    Extra3,
    Extra4,
    Extra5,
    Extra6,
    Extra7,
    Extra8,
    PoisonedGamma,
}

/// A set of death types, as a `DeathTypes` line reads it, `DeathTypeFlags`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DeathTypes(u32);

impl DeathType {
    /// Each type's name, as the game's INI writes it.
    const NAMES: [&str; 21] = [
        "NORMAL",
        "NONE",
        "CRUSHED",
        "BURNED",
        "EXPLODED",
        "POISONED",
        "TOPPLED",
        "FLOODED",
        "SUICIDED",
        "LASERED",
        "DETONATED",
        "SPLATTED",
        "POISONED_BETA",
        "EXTRA_2",
        "EXTRA_3",
        "EXTRA_4",
        "EXTRA_5",
        "EXTRA_6",
        "EXTRA_7",
        "EXTRA_8",
        "POISONED_GAMMA",
    ];

    /// The type a weapon's `DeathType` line names, of either case, as `INI::parseIndexList` finds
    /// it.
    pub(crate) fn read(at: &IniLine<'_>) -> Result<Self, IniError> {
        let named = Self::ALL.map(|death| (death.name(), death));
        at.listed(&named)
    }

    /// Its place in `ALL`.
    pub(crate) const fn index(self) -> usize {
        self as usize
    }

    /// Its name, as the game's INI writes it.
    pub(crate) const fn name(self) -> &'static str {
        Self::NAMES[self.index()]
    }

    /// The mode's death kind of it, its name in lowercase.
    pub(crate) fn kind(self) -> DeclaredName {
        DeclaredName::new(&self.name().to_ascii_lowercase())
            .expect("a death type is a declared name")
    }
}

impl DeathTypes {
    /// Every type, as a module's `DeathTypes` starts.
    pub(crate) const ALL: Self = Self((1 << DeathType::NAMES.len()) - 1);

    /// The set a `DeathTypes` line names, as `INI::parseDeathTypeFlags` reads it.
    pub(crate) fn read(at: &IniLine<'_>) -> Result<Self, IniError> {
        Ok(Self(at.flags_from_all(&DeathType::NAMES)?))
    }

    pub(crate) const fn contains(self, death: DeathType) -> bool {
        self.0 & (1 << death.index()) != 0
    }

    /// Whether it holds no type.
    pub(crate) const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Whether it holds a type `other` holds.
    pub(crate) const fn overlaps(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }

    /// The engine's death kinds it takes, in the order of `ALL`: none when it holds every type,
    /// as a list of no kind takes every death.
    pub(crate) fn kinds(self) -> Vec<DeclaredName> {
        if self == Self::ALL {
            Vec::new()
        } else {
            self.iter().map(DeathType::kind).collect()
        }
    }

    /// The types it holds, in the order of `ALL`.
    pub(crate) fn iter(self) -> impl Iterator<Item = DeathType> {
        DeathType::ALL
            .into_iter()
            .filter(move |&death| self.contains(death))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::zero_hour::format::ini::ini_text::IniText;

    #[test]
    fn a_death_type_reads_by_its_name_and_a_set_by_its_flags() {
        assert_eq!(DeathType::ALL.len(), DeathType::NAMES.len());
        for (at, death) in DeathType::ALL.into_iter().enumerate() {
            assert_eq!(death.index(), at);
        }
        assert_eq!(
            DeathType::PoisonedBeta.kind(),
            DeclaredName::new("poisoned_beta").unwrap()
        );
        // Each line read as the first of a text, of its tokens after its key.
        let line = |text: &str, read: fn(&IniLine<'_>) -> Result<Vec<DeathType>, IniError>| {
            let text = IniText::of(text.as_bytes());
            let lines = text.lines();
            let line = lines.iter().next().unwrap();
            read(&line)
        };
        let one = |at: &IniLine<'_>| DeathType::read(at).map(|death| vec![death]);
        let set = |at: &IniLine<'_>| DeathTypes::read(at).map(|set| set.iter().collect());
        assert_eq!(
            line("DeathType = suicided", one),
            Ok(vec![DeathType::Suicided])
        );
        assert_eq!(
            line("DeathType = MELTED", one),
            Err(IniError::NotListed { line: 1 })
        );
        // From every type, `NONE` none, `+` one more and `-` one less; `ALL` every one again.
        assert_eq!(
            line("DeathTypes = NONE +CRUSHED +SPLATTED", set),
            Ok(vec![DeathType::Crushed, DeathType::Splatted])
        );
        let all_but = line("DeathTypes = ALL -LASERED", set).unwrap();
        assert_eq!(all_but.len(), 20);
        assert!(!all_but.contains(&DeathType::Lasered));
        assert_eq!(
            line("DeathTypes = +BURNED", set).unwrap(),
            DeathTypes::ALL.iter().collect::<Vec<_>>()
        );
        assert_eq!(
            line("DeathTypes = NONE +MELTED", set),
            Err(IniError::NotListed { line: 1 })
        );
        // Its kinds: none of every type, as a list of no kind takes every death; else each.
        let kinds = |text: &str| {
            let text = IniText::of(text.as_bytes());
            let lines = text.lines();
            DeathTypes::read(&lines.iter().next().unwrap())
                .unwrap()
                .kinds()
        };
        assert_eq!(kinds("DeathTypes = ALL"), Vec::<DeclaredName>::new());
        assert_eq!(
            kinds("DeathTypes = NONE +SPLATTED +CRUSHED"),
            [DeathType::Crushed.kind(), DeathType::Splatted.kind()]
        );
    }
}
