use campfire_common::DeclaredName;
use campfire_declarations::{BookCx, BookError, ById, ByIdBuilder, PerId};
use campfire_math::Num;
use campfire_values::{DamageKind, Names, UnitType};

use crate::error::UndyingError;
use crate::second_life_data::SecondLifeData;
use crate::undying_data::UndyingData;

/// A unit type's floor of life: the least life a damage of a kind not in `lethal` leaves its
/// unit, as Dota's `MODIFIER_PROPERTY_MIN_HEALTH` holds a hero above it and Zero Hour's
/// `HighlanderBody` keeps 1 health (04-capabilities/combat.md, A type may be undying).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Undying {
    pub floor: Num,
    pub lethal: Box<[DamageKind]>,
}

impl Undying {
    /// The most of `amount`, a damage of `kind`, that a unit of `current` life takes: all of it
    /// for a lethal kind, else none past the floor.
    pub fn bound(&self, kind: DamageKind, current: Num, amount: Num) -> Num {
        if self.lethal.contains(&kind) {
            return amount;
        }
        amount.min((current - self.floor).max(Num::ZERO))
    }

    /// The floor of each unit type that stands with an `undying`, of the mode's damage kinds; an
    /// error for a floor not above 0, a type that also lives twice, or a kind the match does not
    /// have.
    pub(crate) fn book(cx: &BookCx<'_>) -> Result<ById<UnitType, Self>, BookError> {
        let kinds = cx.names_if::<DamageKind>()?;
        let no_kinds = Names::default();
        let kinds = kinds.map_or(&no_kinds, |kinds| &**kinds);
        let mut book = ByIdBuilder::default();
        for unit in cx.standing() {
            let Some(data) = unit.data.section::<UndyingData>() else {
                continue;
            };
            if data.floor <= Num::ZERO {
                return Err(unit.at().rule(UndyingError::Floor));
            }
            if unit.data.section::<SecondLifeData>().is_some() {
                return Err(unit.at().rule(UndyingError::SecondLife));
            }
            let fail = |unknown| unit.at().unknown(unknown);
            let kind = |name: &DeclaredName| kinds.try_named(name.as_str()).map_err(fail);
            let lethal = data.lethal.iter().map(kind).collect::<Result<_, _>>()?;
            let floor = data.floor;
            book.set(unit.unit_type, Self { floor, lethal });
        }
        Ok(book.build())
    }
}

impl PerId<UnitType> for Undying {
    const SCRIPTS_ONLY: bool = false;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_damage_leaves_the_floor_but_of_a_lethal_kind() {
        // A floor of 1 against fire, and none against the unresistable: of 50 life, a fire of 30
        // takes 30, one of 60 takes 49 and leaves 1; of 1 life, a fire takes nothing; of 0.5,
        // below the floor as a lethal damage left it, nothing; the unresistable takes all of 60.
        let kinds = Names::<DamageKind>::unique(["fire", "unresistable"]);
        let [fire, unresistable] = ["fire", "unresistable"].map(|kind| kinds.named(kind).unwrap());
        let undying = Undying {
            floor: Num::ONE,
            lethal: [unresistable].into(),
        };
        let take = |kind, current: i64, amount: i64| {
            undying.bound(kind, Num::int(current), Num::int(amount))
        };
        assert_eq!(take(fire, 50, 30), Num::int(30));
        assert_eq!(take(fire, 50, 60), Num::int(49));
        assert_eq!(take(fire, 1, 60), Num::ZERO);
        assert_eq!(undying.bound(fire, Num::HALF, Num::ONE), Num::ZERO);
        assert_eq!(take(unresistable, 50, 60), Num::int(60));
    }
}
