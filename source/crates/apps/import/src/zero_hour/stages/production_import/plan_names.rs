use campfire_common::DeclaredName;

use crate::zero_hour::format::ini::battle_plan::BattlePlan;

/// The names of a plan's modifiers, which its start actions take: `held`, `plan_<plan>`, the
/// center's while the plan stands; `given`, `plan_<plan>_members`, the player modifier it gives;
/// and `unpacking`, `plan_<plan>_unpacking`, the center's while the plan unpacks.
#[derive(Debug)]
pub(crate) struct PlanNames {
    pub(crate) held: DeclaredName,
    pub(crate) given: DeclaredName,
    pub(crate) unpacking: DeclaredName,
}

impl PlanNames {
    /// The names of `plan`'s modifiers.
    pub(crate) fn of(plan: BattlePlan) -> Self {
        let named = |suffix: &str| Self::name(&format!("plan_{}{suffix}", plan.name()));
        Self {
            held: named(""),
            given: named("_members"),
            unpacking: named("_unpacking"),
        }
    }

    /// The center's modifier while it packs `from` to unpack `to`,
    /// `plan_<from>_packing_for_<to>`.
    pub(crate) fn packing(from: BattlePlan, to: BattlePlan) -> DeclaredName {
        Self::name(&format!("plan_{}_packing_for_{}", from.name(), to.name()))
    }

    /// The center's modifier while a change paralyzes the members, `plan_paralysis`.
    pub(crate) fn paralysis() -> DeclaredName {
        Self::name("plan_paralysis")
    }

    /// The player modifier `paralysis` gives, which disables the members, `plan_paralyzed`.
    pub(crate) fn paralyzed() -> DeclaredName {
        Self::name("plan_paralyzed")
    }

    fn name(name: &str) -> DeclaredName {
        DeclaredName::new(name).expect("a plan's name is short")
    }
}
