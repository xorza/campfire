use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::query::{Has, QueryData, Without};
use bevy_ecs::system::{Local, Query, Res, ResMut};
use bevy_ecs::world::World;
use campfire_common::{PlayerSlot, Tick};
use campfire_declarations::ById;
use campfire_players::{GainKind, PlayerResources, PlayerRowsMut, PlayersWorld};
use campfire_sim::{
    DueIndex, DueUnit, SimComponent, SimTick, StableId, TimedKept, TimedProcess, TimedRuns,
};
use campfire_states::{NotSent, Replication};
use campfire_stats::UnitStats;
use campfire_units::{Dead, LeaveCause, Owner, Unfinished, UnitEntity};
use campfire_values::{NameId, ResourceId, UnitType};
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::type_income::{TypeIncome, TypePays};

/// The clock of a unit's income (04-capabilities/games.md, Income over time): the tick its next
/// period ends in, and where its capture's bonus stands; it pays the unit's owner, whose change
/// reaches it as it is made. State, of each unit of a type of an income, from its spawn, whose
/// insert pushes it into the index of the periods due.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[component(on_insert = DueIndex::<Self>::pushed)]
pub struct IncomeClock {
    next: Tick,
    bonus: CaptureBonus,
}

/// Where a unit's capture bonus stands, as Zero Hour's `AutoDepositUpdate` awards its
/// `InitialCaptureBonus`: waiting for the end of the unit's first period, due from then to the
/// first capture by an owner, and paid after it, for good.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CaptureBonus {
    Waiting,
    Due,
    Paid,
}

/// What the pass of incomes reads of a unit due, and its clock, which it steps.
#[derive(QueryData)]
#[query_data(mutable)]
pub(crate) struct IncomeUnit {
    clock: &'static mut IncomeClock,
    unit_type: &'static UnitType,
    owner: Option<&'static Owner>,
    unfinished: Has<Unfinished>,
    stats: Option<&'static UnitStats>,
}

/// A payment of the tick's incomes: the unit's stable id, which orders them, its owner, and what
/// it pays in its resource.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Income {
    unit: StableId,
    player_slot: PlayerSlot,
    resource: ResourceId,
    amount: i64,
}

impl IncomeClock {
    /// The clock of a unit that spawns at `now`, of a type of `income`.
    pub(crate) const fn spawned(now: Tick, income: &TypeIncome) -> Self {
        Self {
            next: now.after(income.period),
            bonus: CaptureBonus::Waiting,
        }
    }

    /// Takes a capture of the unit at `now`, of `income`, a change to an owner: starts the period
    /// again, and pays the bonus while it is due. What the capture pays.
    fn captured(&mut self, now: Tick, income: &TypeIncome) -> i64 {
        self.next = now.after(income.period);
        if self.bonus == CaptureBonus::Due && income.capture > 0 {
            self.bonus = CaptureBonus::Paid;
            return i64::from(income.capture);
        }
        0
    }

    /// Ends the unit's period at `now`, its end or after, of `income`: starts the next, and makes
    /// a waiting bonus due.
    fn end_period(&mut self, now: Tick, income: &TypeIncome) {
        debug_assert!(now >= self.next, "a period ends at its end or after");
        self.next = now.after(income.period);
        if self.bonus == CaptureBonus::Waiting {
            self.bonus = CaptureBonus::Due;
        }
    }

    /// Pays the incomes of the units whose period ended, by the stable ids of their units: each
    /// starts its next period, and its owner takes what it pays, in the type's resource, a
    /// payment past what a resource holds not made, as a bounty's is not. A unit dead or out of
    /// the world pays none, and one out of the world is due again as it comes back.
    pub(crate) fn pay(
        (tick, book): (Res<'_, SimTick>, Res<'_, ById<UnitType, TypeIncome>>),
        (mut index, mut due): (ResMut<'_, DueIndex<Self>>, Local<'_, Vec<DueUnit>>),
        mut units: Query<'_, '_, IncomeUnit, Without<Dead>>,
        mut resources: PlayerRowsMut<'_, '_, PlayerResources>,
        mut incomes: Local<'_, Vec<Income>>,
    ) {
        let now = tick.start();
        due.clear();
        index.take_due(now, &mut due);
        incomes.clear();
        for &DueUnit { id, entity } in &*due {
            let Ok(mut held) = units.get_mut(entity) else {
                continue;
            };
            if held.clock.next > now {
                index.push(held.clock.next, id, entity);
                continue;
            }
            let income = book
                .get(*held.unit_type)
                .expect("a unit of an income clock has an income");
            held.clock.end_period(now, income);
            index.push(held.clock.next, id, entity);
            let (Some(owner), false) = (held.owner, held.unfinished) else {
                continue;
            };
            let amount = match income.pays {
                TypePays::Amount(amount) => i64::from(amount),
                TypePays::Stat(stat) => {
                    let value = held
                        .stats
                        .and_then(|stats| stats.values().get(stat.index()));
                    value.map_or(0, |value| value.floor())
                }
            };
            if amount > 0 {
                incomes.push(Income {
                    unit: id,
                    player_slot: owner.player_slot(),
                    resource: income.resource,
                    amount,
                });
            }
        }
        incomes.sort_unstable();
        for income in &*incomes {
            let owner = Owner::new(income.player_slot);
            if let Some(mut held) = resources.of_mut(Some(&owner)) {
                held.gain(income.resource, income.amount, GainKind::Income);
            }
        }
    }

    /// The mode's leave callback: a living unit of an income that changes to an owner is captured
    /// as the change is made, its clock's insert pushing it at its period's new end, and its new owner
    /// takes the bonus there (02-engine-core.md, A removal runs its callbacks on the remover's path);
    /// a unit left with no owner keeps its period, as `Player::becomingTeamMember` starts the
    /// deposit again for a player alone.
    pub(crate) fn leave(world: &mut World, entities: &[Entity], cause: LeaveCause) {
        let LeaveCause::Owner(to) = cause else {
            return;
        };
        let Some(player_slot) = to.owner else {
            return;
        };
        let now = world.resource::<SimTick>().start();
        for &entity in entities {
            let Ok(unit) = world.get_entity(entity) else {
                continue;
            };
            let (Some(&unit_type), Some(&clock), false) = (
                unit.get::<UnitType>(),
                unit.get::<Self>(),
                unit.contains::<Dead>(),
            ) else {
                continue;
            };
            let book = world.resource::<ById<UnitType, TypeIncome>>();
            let income = book
                .get(unit_type)
                .expect("a unit of an income clock has an income");
            let (resource, mut clock) = (income.resource, clock);
            let capture = clock.captured(now, income);
            world.entity_mut(entity).insert(clock);
            if capture > 0
                && let Some(mut resources) = world.player_resources_mut(player_slot)
            {
                resources.gain(resource, capture, GainKind::Income);
            }
        }
    }
}

/// A period of an income comes due as it ends, on the server, whose units' clocks are state no
/// client holds; a dead unit's comes never.
impl TimedProcess for IncomeClock {
    const RUNS: TimedRuns = TimedRuns::Server;
    const KEPT: TimedKept = TimedKept::BySetters;
    type Parts = (&'static Self, Has<Dead>);
    type Books = ();

    fn due((): &(), (clock, dead): (&Self, bool)) -> Option<Tick> {
        (!dead).then_some(clock.next)
    }
}

impl SimComponent for IncomeClock {
    const NAME: &'static str = "mode.income_clock";
    type Host = UnitEntity;

    // A clock of a unit of no income has no period.
    fn check(&self, world: &World, entity: Entity) -> bool {
        let unit = world.entity(entity);
        unit.get::<UnitType>().is_some_and(|&unit_type| {
            let book = world.get_resource::<ById<UnitType, TypeIncome>>();
            book.is_some_and(|book| book.get(unit_type).is_some())
        })
    }
}

impl Replication for IncomeClock {
    const KIND: DataKind = DataKind::Server;
    type Sending = NotSent;
}
