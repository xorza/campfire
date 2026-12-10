use campfire_actions::{
    ActionBook, ActionCheck, ActionSlot, ActionSlots, Caster, CheckRank, PlayerCooldowns, Purse,
    SlotAim,
};
use campfire_common::Tick;
use campfire_players::PlayerResources;
use campfire_stats::PoolMeters;

/// What the checks of a cast read of its caster, from a query item or from the world: the
/// server's start and resolve and a client's predicted resolve each fill one, so the rule of a
/// cast is held once and the two sides differ only in how they hold the unit and in what tells
/// them of the other units (04-capabilities/actions.md, The server and a prediction share a
/// cast's checks).
#[derive(Debug, Clone, Copy)]
pub(crate) struct CastReads<'a> {
    pub(crate) slots: &'a ActionSlots,
    pub(crate) caster: Caster<'a>,
    pub(crate) lives: bool,
    pub(crate) pools: PoolMeters<'a>,
    pub(crate) resources: Option<&'a PlayerResources>,
    pub(crate) cooldowns: Option<&'a PlayerCooldowns>,
}

/// The cast a check is of: in the tick `now`, at `aim`, its action's values read at `rank`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct CastAt<'b> {
    pub(crate) book: &'b ActionBook,
    pub(crate) now: Tick,
    pub(crate) aim: SlotAim,
    pub(crate) rank: CheckRank,
}

impl<'a> CastReads<'a> {
    /// Whether a unit that `lives` or not, of `caster`, is kept from the action in `slot`: it
    /// lives no more, or its tags or its motion keep it from it.
    pub(crate) fn kept_from(
        caster: Caster<'_>,
        lives: bool,
        slot: Option<ActionSlot>,
        book: &ActionBook,
    ) -> bool {
        !lives || caster.blocked(slot, book)
    }

    /// Whether its caster is kept from the action in `slot`, as `kept_from` says.
    pub(crate) fn blocked(&self, slot: Option<ActionSlot>, book: &ActionBook) -> bool {
        Self::kept_from(self.caster, self.lives, slot, book)
    }

    /// The checks of its `cast`, among units `relation` and `living` tell of.
    pub(crate) const fn check<'b, R, L>(
        self,
        cast: CastAt<'b>,
        relation: R,
        living: L,
    ) -> ActionCheck<'b, 'a, R, L, PoolMeters<'a>> {
        let CastAt {
            book,
            now,
            aim,
            rank,
        } = cast;
        ActionCheck {
            book,
            now,
            caster: self.caster,
            slots: self.slots,
            player: self.cooldowns,
            purse: Purse::of(self.pools, self.resources),
            aim,
            rank,
            relation,
            living,
        }
    }
}
