use std::collections::BTreeMap;

use bevy_ecs::resource::Resource;
use campfire_declarations::{
    Book, BookAt, BookCx, BookError, BookPlace, ById, ByIdBuilder, Section,
};
use campfire_values::{ActionId, Article, NameId, NameKind, NameScope, UnitType, UnknownName};

use crate::build_book::BuildBook;
use crate::error::ProductionDataError;
use crate::mode_limits_data::{LimitData, ModeLimitsData};
use crate::queued_spec::QueuedSpec;
use crate::type_limit_data::TypeLimitData;

/// The mode's `[limits]`, each by its place among their names, the key of each limited unit type,
/// and the key of each train's and build's unit, by action: what a limit counts
/// (04-capabilities/production.md, A type may be limited). Package data, not state.
#[derive(Resource, Debug, Default, PartialEq, Eq)]
#[component(immutable)]
pub struct LimitBook {
    keys: Vec<LimitData>,
    types: ById<UnitType, LimitKey>,
    /// By action, up to the last train or build of a limited type.
    actions: Box<[Option<LimitKey>]>,
}

/// A key of the mode's `[limits]`, by its place among their names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LimitKey(pub(crate) u8);

impl LimitKey {
    /// The place of the key among the mode's.
    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

impl LimitBook {
    /// The most keys a mode names, as a key's place is a `u8`.
    pub const MOST_KEYS: usize = 1 << u8::BITS;

    const NAMES: NameKind = NameKind::new("limit", Article::A, NameScope::Match);

    /// The mode's `[limits]` and the types that name them; an error for more keys than
    /// `MOST_KEYS`, and for a type's key the mode lacks.
    pub fn build(cx: &BookCx<'_>) -> Result<Self, BookError> {
        let none = BTreeMap::new();
        let limits = cx.mode_section::<ModeLimitsData>();
        let limits = limits.map_or(&none, |limits| &limits.0);
        if limits.len() > Self::MOST_KEYS {
            let at = BookAt::mode(BookPlace::Section(ModeLimitsData::KEY));
            let error = ProductionDataError::Limits {
                count: limits.len(),
                most: Self::MOST_KEYS,
            };
            return Err(at.rule(error));
        }
        let mut types = ByIdBuilder::default();
        for unit in cx.standing() {
            let Some(TypeLimitData(name)) = unit.data.section::<TypeLimitData>() else {
                continue;
            };
            let place = limits.keys().position(|key| key == name);
            let place =
                place.ok_or_else(|| unit.at().unknown(UnknownName::new(Self::NAMES, name)))?;
            let key = LimitKey(u8::try_from(place).expect("the keys fit a u8"));
            types.set(unit.unit_type, key);
        }
        let keys = limits.values().cloned().collect();
        let queued = cx.book::<ById<ActionId, QueuedSpec>>()?;
        Ok(Self::new(
            keys,
            types.build(),
            queued,
            cx.book::<BuildBook>()?,
        ))
    }

    /// The book of `keys`, each type of `types` of its key, and each train of `queued` and build
    /// of `builds` of its unit's.
    fn new(
        keys: Vec<LimitData>,
        types: ById<UnitType, LimitKey>,
        queued: &ById<ActionId, QueuedSpec>,
        builds: &BuildBook,
    ) -> Self {
        let trains = queued
            .into_iter()
            .filter_map(|(action, queued)| Some((action, queued.train()?.unit_type)));
        let mut actions = Vec::new();
        for (action, unit_type) in trains.chain(builds.made()) {
            let Some(&key) = types.get(unit_type) else {
                continue;
            };
            if actions.len() <= action.index() {
                actions.resize(action.index() + 1, None);
            }
            actions[action.index()] = Some(key);
        }
        Self {
            keys,
            types,
            actions: actions.into(),
        }
    }

    /// Each key's limit, by its place.
    pub fn keys(&self) -> &[LimitData] {
        &self.keys
    }

    /// The key of `unit_type`, none for a type of no limit.
    pub(crate) fn of_type(&self, unit_type: UnitType) -> Option<LimitKey> {
        self.types.get(unit_type).copied()
    }

    /// The key of the unit `action` trains or builds, none for an action that makes no unit of a
    /// limit.
    pub(crate) fn of_action(&self, action: ActionId) -> Option<LimitKey> {
        self.actions.get(action.index()).copied().flatten()
    }
}

impl Book for LimitBook {
    const SCRIPTS_ONLY: bool = false;
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use super::*;

    impl LimitBook {
        /// The book of `keys`, each type of `types` of the key at its place, and each train of
        /// `queued` and build of `builds` of its unit's, as a load would give them.
        pub fn of(
            keys: Vec<LimitData>,
            types: &[(UnitType, u8)],
            queued: &ById<ActionId, QueuedSpec>,
            builds: &BuildBook,
        ) -> Self {
            let mut by_type = ByIdBuilder::default();
            for &(unit_type, key) in types {
                by_type.set(unit_type, LimitKey(key));
            }
            Self::new(keys, by_type.build(), queued, builds)
        }
    }
}
