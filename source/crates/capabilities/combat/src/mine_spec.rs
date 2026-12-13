use std::num::{NonZeroI64, NonZeroU16};

use campfire_actions::ActionBook;
use campfire_common::DeclaredName;
use campfire_declarations::{BookCx, BookError, BookPlace, ById, ByIdBuilder, PerId};
use campfire_math::{Distance, Num, Rounding};
use campfire_names::{Filters, UnknownName};
use campfire_units::{Life, Orphaned, UnitTypes};
use campfire_values::{ActionId, DamageKind, Named, UnitType};

use crate::combat_data::CombatData;
use crate::error::MineError;
use crate::mine_data::MineData;
use crate::weapon::Weapon;

/// A unit type's mine as a match reads it, package data and not state: its attack, the filters
/// any of which selects a unit that sets it off, its count of mines, how far a toucher moves
/// before it sets it off again, the damage kind of its spends, the least life a spend leaves it
/// and the share of its whole life it loses a second once orphaned, its least gone
/// (04-capabilities/combat.md, A mine is a unit its toucher sets off; 04-capabilities/combat.md, A
/// mine regrows while its maker stands).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MineSpec {
    pub action: ActionId,
    pub touchers: Filters,
    pub count: NonZeroU16,
    pub moved: Distance,
    pub spend: DamageKind,
    pub least: Option<Num>,
    pub drain: Option<Num>,
}

impl PerId<UnitType> for MineSpec {
    const SCRIPTS_ONLY: bool = false;
}

impl MineSpec {
    /// The mine of each unit type that stands with a `combat.mine`: an attack of its package of no
    /// projectile and no speed, touchers of the match's tags, a spend of a damage kind the match
    /// has. An error for a name the package or the match does not have, a weapon that breaks the
    /// rule, no toucher, or a move, a least life or a drain below 0.
    pub(crate) fn book(cx: &BookCx<'_>) -> Result<ById<UnitType, Self>, BookError> {
        let actions = cx.book::<ActionBook>()?;
        let weapons = cx.book::<ById<ActionId, Weapon>>()?;
        let tags = cx.fact::<UnitTypes>()?.tags();
        let kinds = cx.names_if::<DamageKind>()?;
        let mut book = ByIdBuilder::default();
        for unit in cx.standing() {
            let Some(data) = unit.data.section::<CombatData>() else {
                continue;
            };
            let Some(mine) = &data.mine else {
                continue;
            };
            let MineData {
                weapon,
                touchers,
                count,
                moved,
                spend,
                least,
                drain,
            } = mine;
            let at = || BookPlace::UnitType(unit.place());
            let broken = |problem| BookError::rule(unit.package, at(), problem);
            let unknown = |name| BookError::unknown(unit.package, at(), name);
            let action = actions.names().named((unit.package, weapon.as_str()));
            let action =
                action.ok_or_else(|| unknown(UnknownName::new(ActionId::NAMES, weapon)))?;
            if let Some(problem) = Self::problem(weapon, weapons.get(action)) {
                return Err(broken(problem));
            }
            if touchers.is_empty() {
                return Err(broken(MineError::NoTouchers));
            }
            let touchers = Filters::resolve(touchers, tags).map_err(unknown)?;
            let spend = kinds.and_then(|kinds| kinds.named(spend.as_str()));
            let spend =
                spend.ok_or_else(|| unknown(UnknownName::new(DamageKind::NAMES, &mine.spend)))?;
            let moved = Distance::new(*moved).ok_or_else(|| broken(MineError::Negative))?;
            if [least, drain]
                .into_iter()
                .flatten()
                .any(|value| *value < Num::ZERO)
            {
                return Err(broken(MineError::Negative));
            }
            let spec = Self {
                action,
                touchers,
                count: *count,
                moved,
                spend,
                least: *least,
                drain: *drain,
            };
            book.set(unit.unit_type, spec);
        }
        Ok(book.build())
    }

    /// What breaks the rule of a mine of `name`, of `weapon`: a weapon of a projectile or of a
    /// speed, or no weapon at all.
    fn problem(name: &DeclaredName, weapon: Option<&Weapon>) -> Option<MineError> {
        let Some(weapon) = weapon else {
            return Some(MineError::NotAttack(name.clone()));
        };
        if weapon.fires_projectile() {
            Some(MineError::Projectile(name.clone()))
        } else if weapon.is_slow() {
            Some(MineError::Slow(name.clone()))
        } else {
            None
        }
    }

    /// The mines `life` holds of its count, when it falls: its share of the whole rounded up, so a
    /// mine goes off only as the life falls past the share of one, as `MinefieldBehavior::onDamage`
    /// rounds them up on damage. 0 for an empty life.
    pub(crate) fn held_falling(&self, life: Life) -> u16 {
        self.held(life, Rounding::Ceiling)
    }

    /// The mines `life` holds of its count, when it rises: its share of the whole rounded down, so
    /// a mine comes back only as the life rises past the share of one, as
    /// `MinefieldBehavior::onHealing` rounds them down.
    pub(crate) fn held_rising(&self, life: Life) -> u16 {
        self.held(life, Rounding::Floor)
    }

    /// The count's share of `life`'s current of its whole, `rounding` the exact quotient, at most
    /// the count; none for a whole of 0.
    fn held(&self, life: Life, rounding: Rounding) -> u16 {
        let count = self.count.get();
        let whole = i128::from(life.max().to_bits());
        if whole <= 0 {
            return 0;
        }
        let current = i128::from(life.current().max(Num::ZERO).to_bits());
        let held = rounding.divide(i128::from(count) * current, whole);
        u16::try_from(held.min(i128::from(count))).expect("a share of the count fits the count")
    }

    /// The least life of its mine, `orphan` when it is one: none for an orphan of a drain.
    pub(crate) const fn least_of(&self, orphan: Option<&Orphaned>) -> Option<Num> {
        match (orphan, self.drain) {
            (Some(_), Some(_)) => None,
            _ => self.least,
        }
    }

    /// The life a mine of `max` life holds with `left` of its mines: their share of the whole,
    /// rounded up, so `held_rising` gives `left` back and `held_falling` no fewer, and a spend
    /// sets off no mine of its own; at least `least`.
    pub(crate) fn life_of(&self, left: u16, max: Num, least: Option<Num>) -> Num {
        let share = max
            .checked_mul_div_int(
                i64::from(left),
                NonZeroI64::from(self.count).get(),
                Rounding::Ceiling,
            )
            .expect("a share of a life fits");
        least.map_or(share, |least| share.max(least))
    }
}
