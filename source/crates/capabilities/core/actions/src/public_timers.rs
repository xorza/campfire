use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::query::{Changed, Has, Or, QueryData, With};
use bevy_ecs::system::{Local, Query, Res};
use bevy_ecs::world::World;
use campfire_common::Tick;
use campfire_players::Player;
use campfire_sim::{EntityIndex, Removals, SimComponent, StableId};
use campfire_states::{Replication, SentOnChange};
use campfire_units::{Dead, Owner, Unfinished};
use campfire_values::ActionId;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::action_book::ActionBook;
use crate::action_slots::ActionSlots;
use crate::action_slots::slot_times::{SlotTime, SlotTimes};

/// The public cooldowns of a player's units, on its entity: each slot of a public action of each
/// of its units that is no site and lives, by unit and slot, each once, in order, which every
/// client receives (04-capabilities/actions.md, A cooldown may be public). State, sent to every
/// client.
#[derive(Component, Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PublicTimers(Vec<PublicTimer>);

/// A public cooldown: the unit, its slot, the slot's action, and the slot's time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublicTimer {
    pub unit: StableId,
    pub slot: u8,
    pub action: ActionId,
    pub time: SlotTime,
}

/// The units whose public timers may have changed since the last run: a change of their times,
/// their slots or their owner, or a death; a removal of their owner, a revival and a completion
/// come by their removals.
type Moved = Or<(
    Changed<SlotTimes>,
    Changed<ActionSlots>,
    Changed<Owner>,
    Changed<Dead>,
)>;

impl PublicTimers {
    /// Its timers, by unit and slot.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = &PublicTimer> {
        self.0.iter()
    }

    /// Whether any action of `book` is public, as a player then holds these.
    pub(crate) fn any(book: &ActionBook) -> bool {
        book.iter().any(|action| action.cooldown.public())
    }

    /// Keeps each player's public timers as each tick starts, after the waits: a unit whose
    /// times, slots or owner changed, that lost its owner, died or lives again, or whose site
    /// completed is listed again on its owner's, and a unit that is gone leaves them. A player's timers change only
    /// when their list does, so only a change is sent; `fresh` is the scratch of a unit's timers.
    #[expect(
        clippy::too_many_arguments,
        reason = "a system takes each query and event reader it reads as its own parameter"
    )]
    pub(crate) fn list(
        book: Res<'_, ActionBook>,
        index: Res<'_, EntityIndex>,
        moved: Query<'_, '_, Entity, (With<SlotTimes>, Moved)>,
        mut unowned: Removals<'_, '_, Owner>,
        mut completed: Removals<'_, '_, Unfinished>,
        mut revived: Removals<'_, '_, Dead>,
        mut gone: Removals<'_, '_, SlotTimes>,
        units: Query<'_, '_, PublicUnit>,
        mut players: Query<'_, '_, (Entity, &mut Self)>,
        mut fresh: Local<'_, Vec<PublicTimer>>,
    ) {
        if gone.read().count() > 0 {
            for (_, mut timers) in &mut players {
                let list = &mut timers.bypass_change_detection().0;
                let held = list.len();
                list.retain(|timer| index.get(timer.unit).is_some());
                if list.len() < held {
                    timers.set_changed();
                }
            }
        }
        let removed = unowned.read().chain(completed.read()).chain(revived.read());
        for entity in moved.iter().chain(removed) {
            let Ok(unit) = units.get(entity) else {
                continue;
            };
            fresh.clear();
            let owner = unit.owner.filter(|_| unit.listed());
            let owner = owner.and_then(|owner| index.get(StableId::of_player(owner.player_slot())));
            if owner.is_some() {
                unit.push_timers(&book, &mut fresh);
            }
            for (player, mut timers) in &mut players {
                let timers_of = if owner == Some(player) {
                    &fresh[..]
                } else {
                    &[]
                };
                if timers
                    .bypass_change_detection()
                    .replace(*unit.id, timers_of)
                {
                    timers.set_changed();
                }
            }
        }
    }

    /// Puts `timers`, each of `unit`, in order, in place of those of `unit` it holds. Whether it
    /// changed.
    fn replace(&mut self, unit: StableId, timers: &[PublicTimer]) -> bool {
        let start = self.0.partition_point(|timer| timer.unit < unit);
        let end = start + self.0[start..].partition_point(|timer| timer.unit == unit);
        if self.0[start..end] == *timers {
            return false;
        }
        self.0.splice(start..end, timers.iter().copied());
        true
    }
}

/// What the list reads of a unit.
#[derive(QueryData, Debug)]
pub(crate) struct PublicUnit {
    id: &'static StableId,
    owner: Option<&'static Owner>,
    slots: &'static ActionSlots,
    times: &'static SlotTimes,
    unfinished: Has<Unfinished>,
    dead: Has<Dead>,
}

impl PublicUnitItem<'_, '_> {
    /// Whether its public slots are listed: it is no site and lives.
    const fn listed(&self) -> bool {
        !self.unfinished && !self.dead
    }

    /// Pushes onto `list` a timer of each of its slots whose action, by `book`, is public.
    fn push_timers(&self, book: &ActionBook, list: &mut Vec<PublicTimer>) {
        for (slot, held) in self.slots.iter().enumerate() {
            let Some(action) = held.action else {
                continue;
            };
            if !book
                .get(action)
                .is_some_and(|action| action.cooldown.public())
            {
                continue;
            }
            let slot = u8::try_from(slot).expect("a unit holds at most 256 slots");
            let time = self
                .times
                .slot(slot)
                .expect("a unit's slots each have a time");
            list.push(PublicTimer {
                unit: *self.id,
                slot,
                action,
                time,
            });
        }
    }
}

impl PublicTimer {
    /// The first tick its slot may start again, as `now` stands.
    pub const fn ready_by(&self, now: Tick) -> Tick {
        self.time.ready_by(now)
    }
}

impl SimComponent for PublicTimers {
    const NAME: &'static str = "actions.public_timers";
    type Host = Player;

    // Each a slot of a public action, once, in order.
    fn check(&self, world: &World, _: Entity) -> bool {
        let book = world.resource::<ActionBook>();
        self.0
            .is_sorted_by(|a, b| (a.unit, a.slot) < (b.unit, b.slot))
            && self.0.iter().all(|timer| {
                book.get(timer.action)
                    .is_some_and(|action| action.cooldown.public())
            })
    }
}

impl Replication for PublicTimers {
    const KIND: DataKind = DataKind::PublicTimers;
    type Sending = SentOnChange;
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use crate::public_timers::{PublicTimer, PublicTimers};

    impl PublicTimers {
        /// The timers `timers`, which go by unit and slot, as a player's list holds them.
        pub fn sorted(timers: Vec<PublicTimer>) -> Self {
            assert!(
                timers.is_sorted_by(|a, b| (a.unit, a.slot) < (b.unit, b.slot)),
                "a player's timers go by unit and slot"
            );
            Self(timers)
        }
    }
}
