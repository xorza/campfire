use bevy_ecs::resource::Resource;
use campfire_common::DeclaredName;
use campfire_common::Ticks;
use campfire_declarations::{Book, BookCx, BookError, BookPlace, Section};
use campfire_names::MatchNames;
use campfire_names::UnknownName;
use campfire_sim::MatchRate;
use campfire_stats::{ModifierBook, StatBook};
use campfire_units::StatId;
use campfire_values::{DamageKind, ModifierId, Named, PackageIndex, Stat};

use crate::Combat;
use crate::damage_scale::DamageScale;
use crate::mode_combat_data::ModeCombatData;

/// What the mode's `[combat]` binds besides its life pool: the places among the stats of leech from
/// attacks and from other damage, and of the heal scale, without which its rule does nothing; how
/// long after its last strike an attacker counts as assisting in a death, `assist_window_ms` in
/// ticks, without which no one assists; and how long a unit remembers a strike, `attackers_ms` in
/// ticks, without which it does for as long as its attacker lives (04-capabilities/combat.md, A
/// mode may bound how long a strike is remembered); and the modifier a damage that takes life
/// applies to its target (04-capabilities/combat.md, A struck unit holds a modifier for a time);
/// and the stat that scales the damage a unit takes, with the kinds it spares
/// (04-capabilities/combat.md, A stat scales the damage a unit takes). Package data, not state.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq)]
#[component(immutable)]
pub struct CombatBook {
    pub(crate) leech_attack: Option<StatId>,
    pub(crate) leech_other: Option<StatId>,
    pub(crate) heal_scale: Option<StatId>,
    pub(crate) damage_scale: Option<DamageScale>,
    pub(crate) assist_window: Option<Ticks>,
    pub(crate) attackers_kept: Option<Ticks>,
    pub(crate) struck: Option<ModifierId>,
    /// How many death kinds the mode names, which a restored damage's kind is below.
    pub(crate) death_kinds: usize,
}

impl CombatBook {
    /// The book of `rules` at `rate`, each stat resolved by `stat` and each damage kind by
    /// `kind`; the first error either gives. A window past what ticks can count covers the whole
    /// match.
    pub fn new<E>(
        rules: &ModeCombatData,
        rate: MatchRate,
        stat: impl Fn(&Stat) -> Result<StatId, E>,
        kind: impl Fn(&DeclaredName) -> Result<DamageKind, E>,
    ) -> Result<Self, E> {
        let leech = rules.leech.as_ref();
        let bound = |held: Option<&Stat>| held.map(&stat).transpose();
        let damage_scale = rules.damage_scale.as_ref().map(|scale| {
            Ok(DamageScale {
                stat: stat(&scale.stat)?,
                spares: scale.spares.iter().map(&kind).collect::<Result<_, _>>()?,
            })
        });
        Ok(Self {
            leech_attack: bound(leech.and_then(|leech| leech.attack.as_ref()))?,
            leech_other: bound(leech.and_then(|leech| leech.other.as_ref()))?,
            heal_scale: bound(rules.heal_scale.as_ref())?,
            damage_scale: damage_scale.transpose()?,
            assist_window: rules.assist_window_ms.map(|ms| rate.window(ms)),
            attackers_kept: rules.attackers_ms.map(|ms| rate.window(ms)),
            struck: None,
            death_kinds: rules.death_kinds.len(),
        })
    }
}

impl Book for CombatBook {
    const SCRIPTS_ONLY: bool = false;

    fn share(&self, _: &mut MatchNames) {}
}

impl CombatBook {
    /// The mode's `[combat]`, each stat and its struck modifier it names resolved; an error for a
    /// stat or a modifier the mode does not declare.
    pub fn build(cx: &BookCx<'_>) -> Result<Self, BookError> {
        let none = ModeCombatData::default();
        let data = cx.mode_section::<ModeCombatData>().unwrap_or(&none);
        let stats = cx.book::<StatBook>()?;
        let kinds = cx.names_if::<DamageKind>()?;
        let at = || BookPlace::Section(ModeCombatData::KEY);
        let kind = |kind: &DeclaredName| {
            let named = kinds.and_then(|kinds| kinds.named(kind.as_str()));
            named.ok_or_else(|| {
                BookError::unknown(
                    PackageIndex::MODE,
                    at(),
                    UnknownName::new(DamageKind::NAMES, kind),
                )
            })
        };
        let book = Self::new(
            data,
            cx.rate(),
            |stat| stats.named_in(PackageIndex::MODE, at(), stat),
            kind,
        )?;
        let Some(struck) = &data.struck else {
            return Ok(book);
        };
        let modifiers = cx.book::<ModifierBook>()?;
        let struck = modifiers
            .names()
            .named((PackageIndex::MODE, struck.as_str()))
            .ok_or_else(|| Combat::unknown(UnknownName::new(ModifierId::NAMES, struck)))?;
        Ok(Self {
            struck: Some(struck),
            ..book
        })
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use bevy_ecs::world::World;
    use campfire_common::Ticks;
    use campfire_declarations::internals::BookLoad;
    use campfire_stats::PoolBook;
    use campfire_units::PoolId;
    use campfire_values::ModifierId;

    use crate::Combat;
    use crate::combat_book::CombatBook;

    impl CombatBook {
        /// Sets the assist window, as a mode's `assist_window_ms` would.
        pub const fn set_assist_window(&mut self, window: Option<Ticks>) {
            self.assist_window = window;
        }

        /// Sets how long a strike is remembered, as a mode's `attackers_ms` would.
        pub const fn set_attackers_kept(&mut self, kept: Option<Ticks>) {
            self.attackers_kept = kept;
        }

        /// Sets the modifier a struck unit holds, as a mode's `struck` would.
        pub const fn set_struck(&mut self, struck: Option<ModifierId>) {
            self.struck = struck;
        }
    }

    impl Combat {
        /// Binds `life` as the life pool, with no stat bound and no assist window, as a test world
        /// with no mode needs.
        pub fn bind_life(world: &mut World, life: PoolId) {
            PoolBook::amend(world, |_, book| book.set_life(Some(life)));
            CombatBook::default().load_into(world);
        }
    }
}

#[cfg(test)]
mod tests;
