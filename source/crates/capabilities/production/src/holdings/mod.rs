use bevy_ecs::change_detection::{CheckChangeTicks, DetectChanges, Ref, Tick};
use bevy_ecs::entity::{Entities, Entity};
use bevy_ecs::entity_disabling::Disabled;
use bevy_ecs::lifecycle::{Insert, Remove};
use bevy_ecs::observer::On;
use bevy_ecs::query::{Allow, With};
use bevy_ecs::resource::Resource;
use bevy_ecs::system::{Query, Res, ResMut, SystemChangeTick, SystemParam, SystemState};
use bevy_ecs::world::World;
use campfire_common::PlayerSlot;
use campfire_declarations::Cache;
use campfire_math::Num;
use campfire_sim::Unpredicted;
use campfire_stats::{PlayerModifiers, UnitStats};
use campfire_units::{Dead, Owner};
use campfire_values::{NameId, UnitType};

use crate::limit_book::{LimitBook, LimitKey};
use crate::player_power::PlayerPower;
use crate::power_book::PowerBook;
use crate::requirement_book::Required;
use crate::site::Site;
use crate::supply::{SupplyParts, SupplyPartsItem, SupplySums};
use crate::supply_book::SupplyBook;
use crate::supply_cost_book::{SupplyCostBook, SupplyUnit, UnitSupply};
use crate::train_queue::TrainQueue;

/// What the players hold: each one's supply and power, the types of its living, complete units,
/// which a requirement finds, and its count of each key of the limits. It keeps what each unit
/// counts for, and follows only the units that changed since: those whose owner, type, death, site
/// or presence came or went, as its observers mark them, and those whose queue or, in a mode that
/// counts power, whose stats changed, by its change tick. Derived, never state:
/// a following reader finds it as a count of the match would (04-capabilities/production.md,
/// Supply and holdings follow what changed).
#[derive(Resource, Debug, Default)]
pub(crate) struct Holdings {
    /// What each unit counts for, by its entity's index.
    units: Vec<Option<Share>>,
    /// Each player's supply, by slot.
    players: Vec<SupplySums>,
    /// Each player's power, by slot.
    power: Vec<PowerSums>,
    /// The types of the living, complete units each player holds, each with its count, by owner,
    /// then type.
    held: Vec<HeldCount>,
    /// The living units of each key of the limits each player holds, sites among them, with the
    /// trains of them it queues, by owner, then key (04-capabilities/production.md, A type may be
    /// limited).
    limited: Vec<LimitCount>,
    /// What each unit counts for of the limits, itself and its queued trains, by its entity's
    /// index, then key.
    counted: Vec<KeyShare>,
    /// The units the observers marked since the last follow.
    marked: Vec<Entity>,
    /// The run of the last follow; none before the first, which counts every unit.
    followed: Option<Tick>,
}

/// What a unit counts for: its owner's supply and, living and complete, its type and its stat
/// of power, 0 in a mode that counts none.
#[derive(Debug, Clone, Copy)]
struct Share {
    entity: Entity,
    owner: PlayerSlot,
    supply: UnitSupply,
    held: Option<UnitType>,
    power: Num,
}

/// A player's power: the bits of what its units give and take, each a sum of `Num`s, so no count
/// of the units' power overflows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct PowerSums {
    given: i128,
    used: i128,
}

/// How many living, complete units of a type a player holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct HeldCount {
    owner: PlayerSlot,
    unit_type: UnitType,
    count: u32,
}

impl HeldCount {
    /// How many units of `unit_type` `owner` holds, of `held`, in the holdings' order.
    pub(crate) fn of(held: &[Self], owner: PlayerSlot, unit_type: UnitType) -> u32 {
        Self::at(held, owner, unit_type).map_or(0, |found| held[found].count)
    }

    /// Where `owner`'s count of `unit_type` stands in `held`, by owner, then type, or would.
    fn at(held: &[Self], owner: PlayerSlot, unit_type: UnitType) -> Result<usize, usize> {
        held.binary_search_by_key(&(owner, unit_type), |held| (held.owner, held.unit_type))
    }
}

/// What a train holds of its player's as it joins a queue: the supply its unit uses, 0 in a match
/// of no supply, and one of the key of its unit's limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Reserved {
    pub(crate) owner: PlayerSlot,
    pub(crate) supply: u32,
    pub(crate) limit: Option<LimitKey>,
}

/// How many units of a key of the limits a player holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct LimitCount {
    owner: PlayerSlot,
    key: LimitKey,
    count: u32,
}

/// How many units of a key of the limits a unit counts for, itself or queued, by its entity's
/// index.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct KeyShare {
    at: u32,
    key: LimitKey,
    count: u32,
}

/// The units the players own as the holdings follow them, riders among them, which leave the world
/// but not their player's count: what supply counts of each, in a mode that counts it, the queues,
/// by change tick, the owned units' stats, which power counts by, in a mode that counts it, and
/// whether an entity a share names still stands (04-capabilities/production.md, A rider counts for
/// its player).
#[derive(SystemParam, Debug)]
pub(crate) struct OwnedUnits<'w, 's> {
    rules: Res<'w, SupplyBook>,
    costs: Res<'w, SupplyCostBook>,
    power: Res<'w, PowerBook>,
    limits: Res<'w, LimitBook>,
    units: Query<'w, 's, (Entity, &'static Owner, SupplyParts), Allow<Disabled>>,
    queues: Query<'w, 's, (Entity, Ref<'static, TrainQueue>), Allow<Disabled>>,
    stats: Query<'w, 's, (Entity, Ref<'static, UnitStats>), (With<Owner>, Allow<Disabled>)>,
    entities: &'w Entities,
    ticks: SystemChangeTick,
}

impl Holdings {
    /// Counts the units the match starts with, so a check before the first tick, as a bot's
    /// first think, finds them as a check in a tick does; nothing in a match with no production
    /// (04-capabilities/production.md, The holdings count from the start).
    pub(crate) fn start(world: &mut World) {
        if !world.contains_resource::<Self>() {
            return;
        }
        let mut state = SystemState::<(ResMut<'_, Self>, OwnedUnits<'_, '_>)>::new(world);
        let (mut holdings, owned) = state
            .get_mut(world)
            .expect("a match of production holds the books its units count by");
        holdings.follow(&owned);
    }

    /// Follows the units as a tick starts, for the scripts that read how many of a type a player
    /// holds. Only a server counts them for one.
    pub(crate) fn refresh(owned: OwnedUnits<'_, '_>, mut holdings: ResMut<'_, Self>) {
        holdings.follow(&owned);
    }

    /// Follows `owned`: counts again each unit marked, or whose queue changed since the last
    /// follow, or whose stats did in a mode that counts power; or every unit at the first, and
    /// after a supply or power book changed.
    pub(crate) fn follow(&mut self, owned: &OwnedUnits<'_, '_>) {
        let now = owned.ticks.this_run();
        // A change in the last follow's own run may have come after it read.
        let changed = |at: Tick, last: Tick| at == last || at.is_newer_than(last, now);
        let books = [
            owned.rules.last_changed(),
            owned.costs.last_changed(),
            owned.power.last_changed(),
            owned.limits.last_changed(),
        ];
        let last = self
            .followed
            .filter(|&last| !books.iter().any(|&book| changed(book, last)));
        let Some(last) = last else {
            self.units.clear();
            self.players.clear();
            self.power.clear();
            self.held.clear();
            self.limited.clear();
            self.counted.clear();
            self.marked.clear();
            for (entity, owner, parts) in &owned.units {
                self.add(entity, owner.player_slot(), &parts, owned);
            }
            self.followed = Some(now);
            return;
        };
        self.marked.extend(
            owned
                .queues
                .iter()
                .filter(|(_, queue)| changed(queue.last_changed(), last))
                .map(|(entity, _)| entity),
        );
        if owned.power.counts() {
            self.marked.extend(
                owned
                    .stats
                    .iter()
                    .filter(|(_, stats)| changed(stats.last_changed(), last))
                    .map(|(entity, _)| entity),
            );
        }
        self.marked.sort_unstable();
        self.marked.dedup();
        let mut marked = std::mem::take(&mut self.marked);
        for &entity in &marked {
            self.recount(entity, owned);
        }
        marked.clear();
        self.marked = marked;
        self.followed = Some(now);
    }

    /// The types of the living, complete units each player holds, each with its count, by owner,
    /// then type.
    pub(crate) fn held(&self) -> &[HeldCount] {
        &self.held
    }

    /// What `player_slot` uses.
    pub(crate) fn used(&self, player_slot: PlayerSlot) -> u64 {
        self.players
            .get(player_slot.index())
            .map_or(0, |sums| sums.used)
    }

    /// What `player_slot`'s units give, at most `max`.
    pub(crate) fn cap(&self, player_slot: PlayerSlot, max: u64) -> u64 {
        let sums = self.players.get(player_slot.index()).copied();
        sums.unwrap_or_default().cap(max)
    }

    /// What `player_slot`'s units give and take of power, each at most the most a `Num` holds.
    pub(crate) fn power(&self, player_slot: PlayerSlot) -> PlayerPower {
        let sums = self.power.get(player_slot.index()).copied();
        let sums = sums.unwrap_or_default();
        let num = |bits: i128| Num::from_bits(i64::try_from(bits).unwrap_or(i64::MAX));
        PlayerPower::new(num(sums.given), num(sums.used))
    }

    /// Whether `player_slot` has room for `cost` more under its cap of at most `max`.
    pub(crate) fn has_room(&self, player_slot: PlayerSlot, cost: u32, max: u64) -> bool {
        self.used(player_slot) + u64::from(cost) <= self.cap(player_slot, max)
    }

    /// Counts what `reserved` holds, as a train joins the queue of `producer`, whose share then
    /// holds it, so a count of its queue gives the same.
    pub(crate) fn reserve(&mut self, producer: Entity, reserved: Reserved) {
        let Reserved {
            owner: player_slot,
            supply: cost,
            limit,
        } = reserved;
        let at = Self::index(producer);
        let share = self.units.get_mut(at).and_then(Option::as_mut);
        let share = share.filter(|share| share.entity == producer && share.owner == player_slot);
        let share = share.expect("a train joins the queue of a unit of its player's");
        share.supply.used += u64::from(cost);
        self.sums_mut(player_slot).used += u64::from(cost);
        if let Some(key) = limit {
            self.count_limit(producer, player_slot, key);
        }
    }

    /// How many units of `key` `owner` holds, sites and queued trains among them.
    pub(crate) fn limit_count(&self, owner: PlayerSlot, key: LimitKey) -> u32 {
        self.limit_at(owner, key)
            .map_or(0, |found| self.limited[found].count)
    }

    /// Whether a follow counted the units, as each tick's first does.
    pub(crate) const fn followed(&self) -> bool {
        self.followed.is_some()
    }

    /// Whether `owner`, who holds `modifiers`, holds what `required` needs, a unit of one type of
    /// each of its entries: one with no `requires` needs nothing, and a unit no player owns meets
    /// no need.
    pub(crate) fn meet(
        &self,
        owner: Option<PlayerSlot>,
        modifiers: Option<&PlayerModifiers>,
        required: Option<Required<'_>>,
    ) -> bool {
        debug_assert!(
            self.followed.is_some(),
            "the holdings follow the units before a requirement reads them"
        );
        let Some(required) = required else {
            return true;
        };
        let Some(owner) = owner else {
            return false;
        };
        let mut units = required.units();
        let units = units.all(|any| {
            any.iter()
                .any(|&unit_type| self.held_at(owner, unit_type).is_ok())
        });
        let modifiers = required
            .modifiers
            .iter()
            .all(|&modifier| modifiers.is_some_and(|held| held.holds(modifier)));
        units && modifiers
    }

    /// Marks each unit that gains a part the holdings count, or that a client starts to hide.
    pub(crate) fn inserted(
        inserted: On<'_, '_, Insert<(Owner, UnitType, Dead, Site, TrainQueue, Unpredicted)>>,
        mut holdings: ResMut<'_, Self>,
    ) {
        holdings.mark(inserted.entity);
    }

    /// Marks each unit that loses a part the holdings count, is despawned, or that a client
    /// starts to predict.
    pub(crate) fn removed(
        removed: On<'_, '_, Remove<(Owner, UnitType, Dead, Site, TrainQueue, Unpredicted)>>,
        mut holdings: ResMut<'_, Self>,
    ) {
        holdings.mark(removed.entity);
    }

    /// The observer of Bevy's check of change ticks, which clamps each tick older than the
    /// maximum change age: the last follow's clamps too, so a queue's change after it, clamped
    /// to the same tick, still reads as one since.
    pub(crate) fn aged(aged: On<'_, '_, CheckChangeTicks>, mut holdings: ResMut<'_, Self>) {
        if let Some(followed) = &mut holdings.followed {
            followed.check_tick(*aged);
        }
    }

    /// Marks `entity` for the next follow; before the first, which counts every unit, none.
    fn mark(&mut self, entity: Entity) {
        if self.followed.is_some() {
            self.marked.push(entity);
        }
    }

    /// Counts `entity` again: takes out the share its index holds, its own or that of a unit gone
    /// whose index it took, and puts in its own as it stands, if the players own it.
    fn recount(&mut self, entity: Entity, owned: &OwnedUnits<'_, '_>) {
        let at = Self::index(entity);
        if let Some(&Some(share)) = self.units.get(at)
            && (share.entity == entity || !owned.entities.contains(share.entity))
        {
            self.units[at] = None;
            self.take(share);
        }
        if let Ok((entity, owner, parts)) = owned.units.get(entity) {
            self.add(entity, owner.player_slot(), &parts, owned);
        }
    }

    /// Adds what the unit `entity` that `owner` owns counts for, as `parts` say: its supply only
    /// in a mode that counts it.
    fn add(
        &mut self,
        entity: Entity,
        owner: PlayerSlot,
        parts: &SupplyPartsItem<'_, '_>,
        owned: &OwnedUnits<'_, '_>,
    ) {
        let Some(unit) = parts.unit() else {
            return;
        };
        let supply = if owned.rules.counts() {
            owned.costs.unit(unit)
        } else {
            UnitSupply::default()
        };
        // A unit's stats are empty until their first refresh, which marks it for the next
        // follow, as a restore and a spawn in the tick leave them.
        let held = parts.held();
        let stats = owned.stats.get(entity).ok();
        let power = owned
            .power
            .stat()
            .filter(|_| held.is_some())
            .zip(stats)
            .and_then(|(stat, (_, stats))| stats.values().get(stat.index()).copied())
            .unwrap_or(Num::ZERO);
        let share = Share {
            entity,
            owner,
            supply,
            held,
            power,
        };
        let at = Self::index(entity);
        if self.units.len() <= at {
            self.units.resize(at + 1, None);
        }
        debug_assert!(
            self.units[at].is_none(),
            "a unit's share is taken out first"
        );
        self.units[at] = Some(share);
        self.count_limits(entity, owner, unit, &owned.limits);
        self.sums_mut(owner).add(share.supply);
        self.power_mut(owner).add(share.power);
        if let Some(unit_type) = share.held {
            match self.held_at(owner, unit_type) {
                Ok(found) => self.held[found].count += 1,
                Err(at) => self.held.insert(
                    at,
                    HeldCount {
                        owner,
                        unit_type,
                        count: 1,
                    },
                ),
            }
        }
    }

    /// Takes out what `share` counted for.
    fn take(&mut self, share: Share) {
        let at = share.entity.index_u32();
        let start = self.counted.partition_point(|counted| counted.at < at);
        let end = start + self.counted[start..].partition_point(|counted| counted.at == at);
        for taken in start..end {
            let KeyShare { key, count, .. } = self.counted[taken];
            let found = self
                .limit_at(share.owner, key)
                .expect("a counted unit's key is counted");
            self.limited[found].count -= count;
            if self.limited[found].count == 0 {
                self.limited.remove(found);
            }
        }
        self.counted.drain(start..end);
        self.sums_mut(share.owner).take(share.supply);
        self.power_mut(share.owner).take(share.power);
        if let Some(unit_type) = share.held {
            let found = self
                .held_at(share.owner, unit_type)
                .expect("a held unit's type is counted");
            self.held[found].count -= 1;
            if self.held[found].count == 0 {
                self.held.remove(found);
            }
        }
    }

    /// Counts the unit `entity` of `owner`, as `unit` stands, for its key of `book`'s, living,
    /// a site or not, and for each of its queued trains' units' keys.
    fn count_limits(
        &mut self,
        entity: Entity,
        owner: PlayerSlot,
        unit: SupplyUnit<'_>,
        book: &LimitBook,
    ) {
        let own = book.of_type(unit.unit_type).filter(|_| !unit.dead);
        let queued = unit.queue.map_or(&[][..], TrainQueue::entries);
        let queued = queued
            .iter()
            .filter_map(|queued| book.of_action(queued.action));
        for key in own.into_iter().chain(queued) {
            self.count_limit(entity, owner, key);
        }
    }

    /// Counts one more unit of `key` for `entity`, of `owner`.
    fn count_limit(&mut self, entity: Entity, owner: PlayerSlot, key: LimitKey) {
        let at = entity.index_u32();
        match (self.counted).binary_search_by_key(&(at, key), |counted| (counted.at, counted.key)) {
            Ok(found) => self.counted[found].count += 1,
            Err(place) => self.counted.insert(place, KeyShare { at, key, count: 1 }),
        }
        match self.limit_at(owner, key) {
            Ok(found) => self.limited[found].count += 1,
            Err(place) => self.limited.insert(
                place,
                LimitCount {
                    owner,
                    key,
                    count: 1,
                },
            ),
        }
    }

    /// Where `owner`'s count of `key` stands among the limited, or would.
    fn limit_at(&self, owner: PlayerSlot, key: LimitKey) -> Result<usize, usize> {
        self.limited
            .binary_search_by_key(&(owner, key), |limited| (limited.owner, limited.key))
    }

    /// Where `owner`'s count of `unit_type` stands among the held, or would.
    fn held_at(&self, owner: PlayerSlot, unit_type: UnitType) -> Result<usize, usize> {
        HeldCount::at(&self.held, owner, unit_type)
    }

    /// `player_slot`'s supply, to change, the players grown to hold it.
    fn sums_mut(&mut self, player_slot: PlayerSlot) -> &mut SupplySums {
        let at = player_slot.index();
        if self.players.len() <= at {
            self.players.resize(at + 1, SupplySums::default());
        }
        &mut self.players[at]
    }

    /// `player_slot`'s power, to change, the players grown to hold it.
    fn power_mut(&mut self, player_slot: PlayerSlot) -> &mut PowerSums {
        let at = player_slot.index();
        if self.power.len() <= at {
            self.power.resize(at + 1, PowerSums::default());
        }
        &mut self.power[at]
    }

    fn index(entity: Entity) -> usize {
        usize::try_from(entity.index_u32()).expect("an entity's index fits usize")
    }
}

impl PowerSums {
    /// Counts a unit's `power`: given above 0, taken below.
    fn add(&mut self, power: Num) {
        let bits = i128::from(power.to_bits());
        if bits > 0 {
            self.given += bits;
        } else {
            self.used -= bits;
        }
    }

    /// Takes out a unit's `power`, as `add` counted it.
    fn take(&mut self, power: Num) {
        let bits = i128::from(power.to_bits());
        if bits > 0 {
            self.given -= bits;
        } else {
            self.used += bits;
        }
        debug_assert!(self.given >= 0, "a power given and taken out was counted");
        debug_assert!(self.used >= 0, "a power used and taken out was counted");
    }
}

impl Cache for Holdings {
    fn installed(_: &World) -> Option<Self> {
        Some(Self::default())
    }

    fn clear(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests;
