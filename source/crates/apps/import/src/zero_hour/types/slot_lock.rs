use campfire_values::FilterTag;

use crate::zero_hour::format::ini::weapon_slot::WeaponSlot;
use crate::zero_hour::rules::rules_names::RulesNames;

/// The lock a weapon of a type of locks fires under (09-zero-hour.md, A lock is a tag of a slot):
/// a switched type's starting slot, while its unit holds the tag of no other slot's lock; another
/// slot, while it holds that slot's; or a slot an assist does not lock, while it does not hold
/// the tag of the slot the assist locks (projectiles-that-can-be-shot.md, An attack may ask for
/// help).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SlotLock {
    Start(WeaponSlot),
    Locked(WeaponSlot),
    Free(WeaponSlot),
}

impl SlotLock {
    /// The lock a weapon of `slot` fires under, of a type whose assist locks `assisting`: the
    /// assist's own, or the slot's while the assist's is not held, as Zero Hour's
    /// `AssistedTargetingUpdate::assistAttack` locks its slot for the assist alone.
    pub(crate) fn assisting(assisting: WeaponSlot, slot: WeaponSlot) -> Self {
        if slot == assisting {
            Self::Locked(slot)
        } else {
            Self::Free(assisting)
        }
    }

    /// Whether a weapon of it fires as its unit starts, before any switch or assist: one of its
    /// starting slot, or of a slot an assist does not lock.
    pub(crate) const fn holds_at_start(self) -> bool {
        matches!(self, Self::Start(_) | Self::Free(_))
    }

    /// The test of a unit's tags it is, by `names`' lock tags: none of another slot's lock for its
    /// starting slot, its slot's lock for another, and not the assist's lock for a slot the assist
    /// does not lock, in the order of the slots.
    pub(crate) fn tags(self, names: &RulesNames) -> impl Iterator<Item = FilterTag> {
        self.terms().map(|(slot, negated)| FilterTag {
            name: names.weapon_lock(slot).clone(),
            negated,
        })
    }

    /// Pushes to `suffix` a code of each of its terms, in the order of the slots: `_l` and the
    /// slot's letter, `p`, `s` or `t`, with `n` before `l` for a lock its unit must not hold, as
    /// `_nls_nlt` for a starting `PRIMARY`.
    pub(crate) fn push_codes(self, suffix: &mut String) {
        for (slot, negated) in self.terms() {
            suffix.push('_');
            if negated {
                suffix.push('n');
            }
            suffix.push('l');
            suffix.push(match slot {
                WeaponSlot::Primary => 'p',
                WeaponSlot::Secondary => 's',
                WeaponSlot::Tertiary => 't',
            });
        }
    }

    /// Its terms: each slot whose lock it tests, and whether its unit must not hold the lock.
    fn terms(self) -> impl Iterator<Item = (WeaponSlot, bool)> {
        WeaponSlot::ALL
            .into_iter()
            .filter_map(move |slot| match self {
                Self::Start(start) => (slot != start).then_some((slot, true)),
                Self::Locked(locked) => (slot == locked).then_some((slot, false)),
                Self::Free(locked) => (slot == locked).then_some((slot, true)),
            })
    }
}
