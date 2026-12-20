use bevy_ecs::entity_disabling::Disabled;
use bevy_ecs::query::{Allow, Has, Without};
use bevy_ecs::system::{Query, Res, SystemParam};
use campfire_actions::{
    ActionBook, ActionCheck, ActionKind, ActionSlots, ActionTarget, Aim, BarredOrder, Caster,
    CheckRank, PlayerBars, PlayerCooldowns, Price, Purse, SlotAim, SlotTimes, StartChecked,
    UseGroup,
};
use campfire_common::Tick;
use campfire_players::{PlayerResources, PlayerRows};
use campfire_sim::{EntityIndex, Position, StableId, Unpredicted};
use campfire_stats::{PlayerModifiers, PoolBook, UnitPoolsReadOnly};
use campfire_units::{Dead, ForcedMove, Owner};
use campfire_values::{Motion, Relation, UnitTags, UnitType};

use crate::held_places::HeldPlaces;
use crate::holdings::Holdings;
use crate::production_books::{ProductionBooks, TrainAdmission, TrainAsk};
use crate::research_check::{Queues, ResearchCheck};
use crate::start_cost::StartCost;
use crate::train_queue::TrainQueue;

/// What tells whether a unit may start the train, the research, the build or the cast one of its
/// slots holds: the actions, the production books and the holdings of a match with production,
/// the players' resources, modifiers and cooldowns, the life pool, and the living units
/// (03-game-scripting.md, A bot reads what its units may start).
#[derive(SystemParam, Debug)]
pub struct StartChecks<'w, 's> {
    index: Res<'w, EntityIndex>,
    actions: Res<'w, ActionBook>,
    books: Option<ProductionBooks<'w, 's>>,
    holdings: Option<Res<'w, Holdings>>,
    resources: PlayerRows<'w, 's, PlayerResources>,
    modifiers: PlayerRows<'w, 's, PlayerModifiers>,
    cooldowns: PlayerRows<'w, 's, PlayerCooldowns>,
    bars: PlayerRows<'w, 's, PlayerBars>,
    life: Option<Res<'w, PoolBook>>,
    units: Query<
        'w,
        's,
        (
            &'static Position,
            &'static UnitType,
            &'static ActionSlots,
            &'static SlotTimes,
            UnitPoolsReadOnly,
            Option<&'static Owner>,
            Option<&'static UnitTags>,
            Option<&'static TrainQueue>,
            Option<&'static HeldPlaces>,
            Has<ForcedMove>,
            Option<&'static UseGroup>,
        ),
        (Without<Dead>, Allow<Unpredicted>),
    >,
    queues: Query<'w, 's, Queues, (Allow<Unpredicted>, Allow<Disabled>)>,
}

impl StartChecks<'_, '_> {
    /// Whether the unit `id` may start, in tick `now`, the train, the research, the build or the
    /// cast its slot `slot` holds whatever its player's resources, and whether they afford it, as
    /// the order's own checks find it as it applies, by the holdings as the last tick left them:
    /// its slot is ready and charged, its player's cooldown of it ended, its pools afford it, and
    /// neither its tags, its motion nor its use group keep it from it; a train or a research also finds room in its unit's queue, a
    /// train with supply room under its player's cap and, at a place, a free place, a research its
    /// modifier neither held nor queued, and a train, a research or a build its player meeting its
    /// `requires`. A build's place, a cast's point and a cast's unit are their orders', which this
    /// tests not, so a cast at a unit may start when it is ready but for its target. False for an
    /// action its player is barred from, any other action, a unit that is gone, and a train, a
    /// research or a build in a match with no production or before its first tick, whose holdings
    /// count no unit yet, are none (04-capabilities/production.md, A computer side's team waits
    /// for its money).
    pub fn may_start(&self, id: StableId, slot: u8, now: Tick) -> Option<StartCost> {
        let entity = self.index.get(id)?;
        let Ok((at, &unit_type, slots, times, pools, owner, tags, queue, places, forced, used)) =
            self.units.get(entity)
        else {
            return None;
        };
        let held = slots.slot(slot).and_then(|held| held.action);
        let barred = |action| {
            let bars = self.bars.of(owner);
            bars.is_some_and(|bars| bars.bars(unit_type, BarredOrder::Action(action)))
        };
        let action = held
            .filter(|&action| !barred(action))
            .and_then(|action| self.actions.get(action))?;
        let target = match action.kind {
            ActionKind::Train | ActionKind::Research => ActionTarget::None,
            // A cast of no target takes none whatever its order names.
            ActionKind::Build | ActionKind::Cast => ActionTarget::Point(at.get()),
            _ => return None,
        };
        let meters = pools.of(self.life.as_deref().and_then(PoolBook::life));
        let check = |price| ActionCheck {
            player: self.cooldowns.of(owner),
            book: &self.actions,
            now,
            caster: Caster::of(tags, Motion::of(forced), used),
            slots,
            purse: Purse::of(meters, self.resources.of(owner)).priced(price),
            aim: SlotAim { slot, target },
            rank: CheckRank::Slots,
            relation: |_| Relation::Friendly,
            living: |_| None,
        };
        let cost = |afforded: bool| {
            if afforded {
                StartCost::Afforded
            } else {
                StartCost::Short
            }
        };
        if action.kind == ActionKind::Cast {
            let ready = |price| match action.aim {
                Aim::Unit { .. } => times.ready_for(&check(price)),
                _ => times.start(check(price)).is_some(),
            };
            return ready(Price::NONE).then(|| cost(ready(Price::FULL)));
        }
        let StartChecked { checked, .. } = times.start(check(Price::NONE))?;
        let cost = cost(times.start(check(Price::FULL)).is_some());
        let holdings = self
            .holdings
            .as_deref()
            .filter(|holdings| holdings.followed());
        let (Some(books), Some(holdings)) = (&self.books, holdings) else {
            return None;
        };
        let player_slot = owner.map(|owner| owner.player_slot());
        let modifiers = self.modifiers.of(owner);
        let admitted = match action.kind {
            ActionKind::Research
                if books
                    .queued
                    .get(checked.id)
                    .and_then(|made| made.research())
                    .is_some_and(|spec| {
                        let check = ResearchCheck {
                            players: &self.modifiers,
                            queued: &books.queued,
                            upgrades: books.upgrades.as_deref(),
                            queues: &self.queues,
                        };
                        check.refuses(spec, id, entity)
                    }) =>
            {
                false
            }
            ActionKind::Train | ActionKind::Research => queue.is_some_and(|queue| {
                let ask = TrainAsk {
                    unit_type,
                    queue,
                    owner: player_slot,
                    modifiers,
                    action: checked.id,
                    places,
                };
                books.admits(holdings, ask) != TrainAdmission::Refused
            }),
            _ => {
                holdings.meet(player_slot, modifiers, books.requirements.of(checked.id))
                    && books.limits.admits(holdings, player_slot, checked.id)
            }
        };
        admitted.then_some(cost)
    }
}
