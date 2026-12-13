use campfire_common::EnumAll;

use crate::zero_hour::format::ini::ini_text::FlagSet;

/// A condition a weapon set or an armor set is for, of `WeaponSetFlags`' and `ArmorSetFlags`'
/// names: one enum for both, as a set's conditions are matched against its own kind's flags alone,
/// and the same name means the same condition in both.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, EnumAll)]
pub(crate) enum SetCondition {
    Veteran,
    Elite,
    Hero,
    PlayerUpgrade,
    CrateUpgradeOne,
    CrateUpgradeTwo,
    VehicleHijack,
    CarBomb,
    MineClearingDetail,
    Rider1,
    Rider2,
    Rider3,
    Rider4,
    Rider5,
    Rider6,
    Rider7,
    Rider8,
    WeakVersusBaseDefenses,
    SecondLife,
}

/// Which kind of set a `Conditions` line is of, whose flags' names it reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SetKind {
    Weapon,
    Armor,
}

/// The conditions of a set, a set of `SetCondition`s.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct SetConditions(u32);

/// A set's `Conditions`, read by the names of its kind's flags, as `BitFlags::parse` reads them:
/// a name of no flag of its kind fails the read.
#[derive(Debug)]
pub(crate) struct SetConditionsReader<'a> {
    pub(crate) kind: SetKind,
    pub(crate) conditions: &'a mut SetConditions,
}

impl SetCondition {
    /// Its name in a weapon set, as `WeaponSetFlags`' list gives it; none for one of the armor's
    /// alone.
    const fn weapon_name(self) -> Option<&'static str> {
        Some(match self {
            Self::Veteran => "VETERAN",
            Self::Elite => "ELITE",
            Self::Hero => "HERO",
            Self::PlayerUpgrade => "PLAYER_UPGRADE",
            Self::CrateUpgradeOne => "CRATEUPGRADE_ONE",
            Self::CrateUpgradeTwo => "CRATEUPGRADE_TWO",
            Self::VehicleHijack => "VEHICLE_HIJACK",
            Self::CarBomb => "CARBOMB",
            Self::MineClearingDetail => "MINE_CLEARING_DETAIL",
            Self::Rider1 => "WEAPON_RIDER1",
            Self::Rider2 => "WEAPON_RIDER2",
            Self::Rider3 => "WEAPON_RIDER3",
            Self::Rider4 => "WEAPON_RIDER4",
            Self::Rider5 => "WEAPON_RIDER5",
            Self::Rider6 => "WEAPON_RIDER6",
            Self::Rider7 => "WEAPON_RIDER7",
            Self::Rider8 => "WEAPON_RIDER8",
            Self::WeakVersusBaseDefenses | Self::SecondLife => return None,
        })
    }

    /// The model condition a rider change gives its object with it, of a rider's condition,
    /// `RIDERn` beside `WEAPON_RIDERn` (`RiderChangeContain`); none for another's.
    pub(crate) const fn model_name(self) -> Option<&'static str> {
        Some(match self {
            Self::Rider1 => "RIDER1",
            Self::Rider2 => "RIDER2",
            Self::Rider3 => "RIDER3",
            Self::Rider4 => "RIDER4",
            Self::Rider5 => "RIDER5",
            Self::Rider6 => "RIDER6",
            Self::Rider7 => "RIDER7",
            Self::Rider8 => "RIDER8",
            _ => return None,
        })
    }

    /// Its name in an armor set, as `ArmorSetFlags`' list gives it; none for one of the weapon's
    /// alone.
    const fn armor_name(self) -> Option<&'static str> {
        Some(match self {
            Self::Veteran => "VETERAN",
            Self::Elite => "ELITE",
            Self::Hero => "HERO",
            Self::PlayerUpgrade => "PLAYER_UPGRADE",
            Self::WeakVersusBaseDefenses => "WEAK_VERSUS_BASEDEFENSES",
            Self::SecondLife => "SECOND_LIFE",
            Self::CrateUpgradeOne => "CRATE_UPGRADE_ONE",
            Self::CrateUpgradeTwo => "CRATE_UPGRADE_TWO",
            _ => return None,
        })
    }

    /// The condition of `name` in a set of `kind`, of either case; none for a name its kind's
    /// flags do not list.
    pub(crate) fn named(kind: SetKind, name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|condition| {
            let listed = match kind {
                SetKind::Weapon => condition.weapon_name(),
                SetKind::Armor => condition.armor_name(),
            };
            listed.is_some_and(|listed| listed.eq_ignore_ascii_case(name))
        })
    }

    /// Its code in the suffix of a test of it.
    pub(crate) const fn code(self) -> &'static str {
        match self {
            Self::Veteran => "v",
            Self::Elite => "e",
            Self::Hero => "h",
            Self::PlayerUpgrade => "u",
            Self::CrateUpgradeOne => "c1",
            Self::CrateUpgradeTwo => "c2",
            Self::VehicleHijack => "vh",
            Self::CarBomb => "cb",
            Self::MineClearingDetail => "md",
            Self::Rider1 => "r1",
            Self::Rider2 => "r2",
            Self::Rider3 => "r3",
            Self::Rider4 => "r4",
            Self::Rider5 => "r5",
            Self::Rider6 => "r6",
            Self::Rider7 => "r7",
            Self::Rider8 => "r8",
            Self::WeakVersusBaseDefenses => "w",
            Self::SecondLife => "s",
        }
    }

    /// Its place in a set of conditions.
    const fn bit(self) -> u32 {
        1 << self as u32
    }

    /// The group of conditions a unit holds one of at most, as its veterancy holds one level, a
    /// salvage crate's second level clears its first (`SalvageCrateCollide`) and a bike holds one
    /// rider; none for a condition held beside any other.
    const fn group(self) -> Option<u8> {
        match self {
            Self::Veteran | Self::Elite | Self::Hero => Some(0),
            Self::CrateUpgradeOne | Self::CrateUpgradeTwo => Some(1),
            Self::Rider1
            | Self::Rider2
            | Self::Rider3
            | Self::Rider4
            | Self::Rider5
            | Self::Rider6
            | Self::Rider7
            | Self::Rider8 => Some(2),
            Self::PlayerUpgrade
            | Self::VehicleHijack
            | Self::CarBomb
            | Self::MineClearingDetail
            | Self::WeakVersusBaseDefenses
            | Self::SecondLife => None,
        }
    }
}

impl SetConditions {
    /// No condition.
    pub(crate) const NONE: Self = Self(0);

    /// Of `conditions`.
    pub(crate) fn of(conditions: impl IntoIterator<Item = SetCondition>) -> Self {
        Self(conditions.into_iter().fold(0, |bits, at| bits | at.bit()))
    }

    /// Whether it holds `condition`.
    pub(crate) const fn holds(self, condition: SetCondition) -> bool {
        self.0 & condition.bit() != 0
    }

    /// How many conditions it holds.
    pub(crate) const fn count(self) -> u32 {
        self.0.count_ones()
    }

    /// The conditions of it or of `other`.
    pub(crate) const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// The conditions of both it and `other`.
    pub(crate) const fn intersection(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }

    /// The conditions of it but not of `other`.
    pub(crate) const fn without(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }

    /// Whether it holds each condition of `other`.
    pub(crate) const fn covers(self, other: Self) -> bool {
        other.0 & !self.0 == 0
    }

    /// Whether a unit may hold all its conditions at once: no two of one group.
    pub(crate) fn may_hold(self) -> bool {
        let mut groups = 0_u8;
        for condition in self.iter() {
            if let Some(group) = condition.group() {
                if groups & (1 << group) != 0 {
                    return false;
                }
                groups |= 1 << group;
            }
        }
        true
    }

    /// Its conditions, in their order.
    pub(crate) fn iter(self) -> impl Iterator<Item = SetCondition> {
        SetCondition::ALL
            .into_iter()
            .filter(move |&condition| self.holds(condition))
    }

    /// Each set of some of its conditions, from none, in the order of their bits.
    pub(crate) fn subsets(self) -> impl Iterator<Item = Self> {
        let all = self.0;
        let mut next = Some(0_u32);
        std::iter::from_fn(move || {
            let at = next?;
            next = (at != all).then(|| (at | !all).wrapping_add(1) & all);
            Some(Self(at))
        })
    }
}

impl FlagSet for SetConditionsReader<'_> {
    fn clear(&mut self) {
        *self.conditions = SetConditions::NONE;
    }

    fn set(&mut self, name: &str, on: bool) -> bool {
        let Some(condition) = SetCondition::named(self.kind, name) else {
            return false;
        };
        let bit = SetConditions::of([condition]);
        *self.conditions = if on {
            self.conditions.union(bit)
        } else {
            self.conditions.without(bit)
        };
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_condition_is_read_by_its_kinds_name_and_a_unit_holds_one_of_a_group() {
        // A crate's level is `CRATEUPGRADE_ONE` in a weapon set and `CRATE_UPGRADE_ONE` in an
        // armor set; a second life is the armor's alone.
        let read = |kind, name| {
            let mut conditions = SetConditions::NONE;
            let taken = SetConditionsReader {
                kind,
                conditions: &mut conditions,
            }
            .set(name, true);
            taken.then_some(conditions)
        };
        let crate_one = Some(SetConditions::of([SetCondition::CrateUpgradeOne]));
        assert_eq!(read(SetKind::Weapon, "crateupgrade_one"), crate_one);
        assert_eq!(read(SetKind::Armor, "CRATE_UPGRADE_ONE"), crate_one);
        assert_eq!(read(SetKind::Weapon, "CRATE_UPGRADE_ONE"), None);
        assert_eq!(read(SetKind::Weapon, "SECOND_LIFE"), None);
        assert_eq!(
            read(SetKind::Armor, "SECOND_LIFE"),
            Some(SetConditions::of([SetCondition::SecondLife]))
        );
        let both = |a, b| SetConditions::of([a, b]).may_hold();
        assert!(both(
            SetCondition::PlayerUpgrade,
            SetCondition::CrateUpgradeTwo
        ));
        assert!(!both(
            SetCondition::CrateUpgradeOne,
            SetCondition::CrateUpgradeTwo
        ));
        assert!(!both(SetCondition::Rider2, SetCondition::Rider5));
        assert!(!both(SetCondition::Veteran, SetCondition::Hero));
    }

    #[test]
    fn the_subsets_of_conditions_run_from_none_to_all() {
        // Of upgrade, bit 3, and crate two, bit 5: none, upgrade, crate two, both.
        let held = SetConditions::of([SetCondition::PlayerUpgrade, SetCondition::CrateUpgradeTwo]);
        let subsets: Vec<SetConditions> = held.subsets().collect();
        assert_eq!(
            subsets,
            [
                SetConditions::NONE,
                SetConditions::of([SetCondition::PlayerUpgrade]),
                SetConditions::of([SetCondition::CrateUpgradeTwo]),
                held
            ]
        );
        assert_eq!(SetConditions::NONE.subsets().count(), 1);
    }
}
