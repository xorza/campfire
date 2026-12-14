use bevy_ecs::query::Allow;
use bevy_ecs::system::{Query, Res, SystemParam};
use campfire_common::PlayerSlot;
use campfire_sim::{EntityIndex, StableId, Unpredicted};
use campfire_values::ActionId;

use crate::holdings::Holdings;
use crate::limit_book::{LimitBook, LimitKey};
use crate::type_limits::TypeLimits;

/// What a limit refuses: the keys of the trains and builds, and the match's limits, which a match
/// with no mode, or a client before the server sends them, holds none of
/// (04-capabilities/production.md, A type may be limited).
#[derive(SystemParam, Debug)]
pub(crate) struct LimitCheck<'w, 's> {
    book: Res<'w, LimitBook>,
    index: Res<'w, EntityIndex>,
    limits: Query<'w, 's, &'static TypeLimits, Allow<Unpredicted>>,
}

impl LimitCheck<'_, '_> {
    /// The key of the unit `action` trains or builds, none for an action that makes no unit of a
    /// limit.
    pub(crate) fn key(&self, action: ActionId) -> Option<LimitKey> {
        self.book.of_action(action)
    }

    /// Whether `owner`, as `holdings` count its units, may start `action`: one that makes no unit
    /// of a limit the match holds, or one of a key it holds fewer units of than the most; none of
    /// no owner.
    pub(crate) fn admits(
        &self,
        holdings: &Holdings,
        owner: Option<PlayerSlot>,
        action: ActionId,
    ) -> bool {
        let Some(key) = self.key(action) else {
            return true;
        };
        let entity = self.index.get(StableId::MATCH);
        let limits = entity.and_then(|entity| self.limits.get(entity).ok());
        limits
            .and_then(|limits| limits.most(key))
            .is_none_or(|most| {
                owner.is_some_and(|owner| holdings.limit_count(owner, key) < most.get())
            })
    }
}
