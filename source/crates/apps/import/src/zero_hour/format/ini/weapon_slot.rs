use campfire_common::EnumAll;

/// A weapon slot of an object, as a field names it, of `TheWeaponSlotTypeNames`, in their order:
/// the one set of them, by which a slot's array is sized and indexed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, EnumAll)]
pub(crate) enum WeaponSlot {
    Primary,
    Secondary,
    Tertiary,
}

impl WeaponSlot {
    /// The slot `name` names, in either case; none for a name of no slot.
    pub(crate) fn of(name: &str) -> Option<Self> {
        let named = |slot: &Self| name.eq_ignore_ascii_case(slot.name());
        Self::ALL.into_iter().find(named)
    }

    /// Its place among the slots, by which an array of them holds its own.
    pub(crate) const fn index(self) -> usize {
        self as usize
    }

    /// The model condition flags a shot of it sets, in lowercase, its `FIRING_` and its
    /// `USING_WEAPON_`, as `getModelConditionForWeaponSlot` gives them.
    pub(crate) const fn firing(self) -> [&'static str; 2] {
        match self {
            Self::Primary => ["firing_a", "using_weapon_a"],
            Self::Secondary => ["firing_b", "using_weapon_b"],
            Self::Tertiary => ["firing_c", "using_weapon_c"],
        }
    }

    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Primary => "PRIMARY",
            Self::Secondary => "SECONDARY",
            Self::Tertiary => "TERTIARY",
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::zero_hour::format::ini::weapon_slot::WeaponSlot;

    #[test]
    fn a_slot_is_named_in_either_case_and_indexed_by_its_place() {
        assert_eq!(WeaponSlot::of("SECONDARY"), Some(WeaponSlot::Secondary));
        assert_eq!(WeaponSlot::of("tertiary"), Some(WeaponSlot::Tertiary));
        assert_eq!(WeaponSlot::of("fourth"), None);
        assert_eq!(WeaponSlot::ALL.map(WeaponSlot::index), [0, 1, 2]);
        let named = WeaponSlot::ALL.map(|slot| WeaponSlot::of(slot.name()));
        assert_eq!(named, WeaponSlot::ALL.map(Some));
        assert_eq!(
            WeaponSlot::ALL.map(WeaponSlot::firing),
            [
                ["firing_a", "using_weapon_a"],
                ["firing_b", "using_weapon_b"],
                ["firing_c", "using_weapon_c"],
            ]
        );
    }
}
