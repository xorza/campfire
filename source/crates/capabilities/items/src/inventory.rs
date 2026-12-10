use std::mem;
use std::num::{NonZeroU8, NonZeroU32, NonZeroUsize};

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_actions::{ActionSlots, ProgressDues, SlotKind, SlotKindBook, SlotsMutItem, UseGroup};
use campfire_declarations::{BookCx, BookError, BookPlace, ById, ByIdBuilder, PerId};
use campfire_names::UnknownName;
use campfire_sim::SimComponent;
use campfire_states::{Replication, SentOnChange};
use campfire_units::UnitEntity;
use campfire_values::{ItemId, Named, ResourceId, UnitType};
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::inventory_data::InventoryData;
use crate::item_book::ItemBook;

/// What a carrier carries: its inventory's slots, in order, each empty or holding a stack of one
/// item type, which fill the action slots of the carrier's `UseGroup`, one each. State of `items`.
#[derive(Component, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Inventory {
    slots: Vec<Option<ItemStack>>,
}

/// A carrier's action slots, with what follows them, the indexes a change of what it has under
/// way pushes it into, and the use group whose slots its inventory fills.
#[derive(Debug)]
pub(crate) struct CarrierSlots<'w, 's, 'd> {
    pub(crate) unit: SlotsMutItem<'w, 's>,
    pub(crate) dues: ProgressDues<'d>,
    pub(crate) group: UseGroup,
}

/// A stack in a slot: its item type, how many, at least one and at most the type's stack, and
/// the uses left of a consumable's item on top.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemStack {
    pub item: ItemId,
    pub count: NonZeroU32,
    pub uses: Option<NonZeroU32>,
}

/// What buying an item costs a carrier, and whether it has room for it: `Inventory::purchase`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Purchase {
    pub price: i64,
    pub room: bool,
}

impl Inventory {
    /// `slots` empty slots.
    pub fn new(slots: NonZeroU8) -> Self {
        Self {
            slots: vec![None; NonZeroUsize::from(slots).get()],
        }
    }

    /// `slots` with an empty slot of `group`'s kind for each of its slots, after the slots of
    /// that kind, as a carrier's are as it spawns.
    pub fn extend_slots(&self, slots: ActionSlots, group: UseGroup) -> ActionSlots {
        let count = u8::try_from(self.slots.len()).expect("an inventory's slots fit u8");
        slots.with_empty(group.kind(), count)
    }

    pub const fn slots(&self) -> &[Option<ItemStack>] {
        self.slots.as_slice()
    }

    /// A purchase of `item` of `book` in `resource` by a carrier of it: its price, the item's cost
    /// less the costs of the components the inventory holds, each item it carries counted for one
    /// of them at most, by slot order, which `given_up` counts slot by slot; and whether the item
    /// has room once they left: a slot of its type with room in its stack, or an empty one.
    pub(crate) fn purchase(
        &self,
        book: &ItemBook,
        item: ItemId,
        resource: ResourceId,
        given_up: &mut Vec<u32>,
    ) -> Purchase {
        let spec = book
            .get(item)
            .expect("an item the shop sells is in the book");
        given_up.clear();
        given_up.resize(self.slots.len(), 0);
        let mut price = spec.cost_in(resource);
        for &component in &spec.components {
            let held = self
                .slots
                .iter()
                .zip(given_up.iter())
                .position(|(slot, &taken)| {
                    slot.is_some_and(|carried| {
                        carried.item == component && carried.count.get() > taken
                    })
                });
            if let Some(at) = held {
                given_up[at] += 1;
                let component = book.get(component).expect("a component is in the book");
                price -= component.cost_in(resource);
            }
        }
        debug_assert!(
            price >= 0,
            "an item costs its components at least, as its book holds"
        );
        Purchase {
            price,
            room: self.place(item, spec.stack, given_up).is_some(),
        }
    }

    /// Gives up the items `given_up` counts from each slot, then puts one `item` of `book` in: on
    /// a stack of its type with room, else in the first empty slot. The purchase found room for
    /// it.
    pub(crate) fn complete(&mut self, book: &ItemBook, item: ItemId, given_up: &[u32]) {
        let spec = book
            .get(item)
            .expect("an item the shop sells is in the book");
        for (slot, &taken) in self.slots.iter_mut().zip(given_up) {
            if let Some(carried) = slot {
                match NonZeroU32::new(carried.count.get() - taken) {
                    Some(count) => carried.count = count,
                    None => *slot = None,
                }
            }
        }
        let at = self
            .place(item, spec.stack, &[])
            .expect("the purchase found room");
        let slot = &mut self.slots[at];
        match slot {
            Some(carried) => {
                carried.count = carried
                    .count
                    .checked_add(1)
                    .expect("a stack below its most");
            }
            None => {
                *slot = Some(ItemStack {
                    item,
                    count: NonZeroU32::MIN,
                    uses: spec.uses,
                });
            }
        }
    }

    /// The slot one more `item`, of `stack` to a slot, goes in once the items `given_up` counts
    /// left, none past its end: the first of its type with room, else the first empty one, or one
    /// they empty.
    fn place(&self, item: ItemId, stack: NonZeroU32, given_up: &[u32]) -> Option<usize> {
        let mut empty = None;
        for (at, slot) in self.slots.iter().enumerate() {
            let taken = given_up.get(at).copied().unwrap_or(0);
            match slot.map(|carried| (carried.item, carried.count.get() - taken)) {
                Some((of, count)) if of == item && count > 0 && count < stack.get() => {
                    return Some(at);
                }
                Some((_, 0)) | None => {
                    empty.get_or_insert(at);
                }
                Some(_) => {}
            }
        }
        empty
    }

    /// Takes the stack in `slot` out; `None` for no such slot, or an empty one.
    pub fn take(&mut self, slot: u8) -> Option<ItemStack> {
        self.slots.get_mut(usize::from(slot))?.take()
    }

    /// Notes in `items` each slot's item type, none for an empty slot, for `follow` to compare.
    pub(crate) fn note(&self, items: &mut Vec<Option<ItemId>>) {
        items.clear();
        items.extend(
            self.slots
                .iter()
                .map(|slot| slot.map(|carried| carried.item)),
        );
    }

    /// Fills each action slot of a slot whose item type differs from `before`'s with its item's
    /// action, or none, afresh, in `carrier`'s slots.
    pub(crate) fn follow(
        &self,
        book: &ItemBook,
        carrier: CarrierSlots<'_, '_, '_>,
        before: &[Option<ItemId>],
    ) {
        let CarrierSlots {
            mut unit,
            mut dues,
            group,
        } = carrier;
        let Some(first) = unit.slots().first_of(group.kind()) else {
            return;
        };
        for (at, (slot, &was)) in self.slots.iter().zip(before).enumerate() {
            let item = slot.map(|carried| carried.item);
            if item != was {
                let action =
                    item.and_then(|item| book.get(item).expect("an item of the book").action);
                let at = u8::try_from(at).expect("a slot index fits u8");
                unit.fill(first + at, action, &mut dues);
            }
        }
    }

    /// Spends a use of the consumable in the item's slot whose action slot is `slot` of
    /// `carrier`'s, when `slot` is one of its inventory's: the item on top goes with its last use,
    /// the next fresh, and the inventory slot with the last item, its action slot then empty and
    /// ready.
    pub(crate) fn spend_use(
        &mut self,
        book: &ItemBook,
        carrier: CarrierSlots<'_, '_, '_>,
        slot: u8,
    ) {
        let CarrierSlots {
            mut unit,
            mut dues,
            group,
        } = carrier;
        let first = unit.slots().first_of(group.kind());
        let Some(at) = first
            .and_then(|first| slot.checked_sub(first))
            .filter(|&at| usize::from(at) < self.slots.len())
        else {
            return;
        };
        let held = &mut self.slots[usize::from(at)];
        let Some(carried) = held else {
            return;
        };
        let Some(uses) = carried.uses else {
            return;
        };
        if let Some(left) = NonZeroU32::new(uses.get() - 1) {
            carried.uses = Some(left);
            return;
        }
        if let Some(count) = NonZeroU32::new(carried.count.get() - 1) {
            carried.count = count;
            carried.uses = book.get(carried.item).expect("an item of the book").uses;
        } else {
            *held = None;
            unit.fill(slot, None, &mut dues);
        }
    }

    /// Swaps slots `from` and `to`, each a slot, empty or not, and their action slots in
    /// `carrier`'s, each keeping its times.
    pub(crate) fn swap_with(
        &mut self,
        from: u8,
        to: u8,
        carrier: Option<CarrierSlots<'_, '_, '_>>,
    ) {
        debug_assert!(
            usize::from(from.max(to)) < self.slots.len(),
            "a swap of two slots"
        );
        self.slots.swap(usize::from(from), usize::from(to));
        if let Some(CarrierSlots {
            mut unit, group, ..
        }) = carrier
            && let Some(first) = unit.slots().first_of(group.kind())
        {
            unit.swap(first + from, first + to);
        }
    }
}

impl SimComponent for Inventory {
    const NAME: &'static str = "items.inventory";
    type Host = UnitEntity;

    // Each of its slots has an action slot of its carrier's use group, which the slot's item
    // fills; each stack is of an item type the book holds, no larger than its type's, and with
    // uses left only for a consumable, no more than its type's.
    fn check(&self, world: &World, entity: Entity) -> bool {
        let group = world
            .get::<ActionSlots>(entity)
            .zip(world.get::<UseGroup>(entity));
        let actions = group.map(|(slots, group)| {
            slots
                .iter()
                .filter(|held| held.kind == group.kind())
                .count()
        });
        if actions.is_some_and(|count| count != self.slots.len()) {
            return false;
        }
        let book = world.resource::<ItemBook>();
        self.slots.iter().flatten().all(|carried| {
            book.get(carried.item).is_some_and(|spec| {
                let uses = match (carried.uses, spec.uses) {
                    (Some(left), Some(most)) => left <= most,
                    (left, most) => left.is_none() && most.is_none(),
                };
                carried.count <= spec.stack && uses
            })
        })
    }
}

impl Replication for Inventory {
    const KIND: DataKind = DataKind::Inventory;
    type Sending = SentOnChange;
}

impl PerId<UnitType> for Inventory {
    const SCRIPTS_ONLY: bool = false;
}

impl Inventory {
    /// The inventory of each unit type that stands with one.
    pub fn book(cx: &BookCx<'_>) -> Result<ById<UnitType, Self>, BookError> {
        let mut book = ByIdBuilder::default();
        for unit in cx.standing() {
            if let Some(data) = unit.data.section::<InventoryData>() {
                book.set(unit.unit_type, Self::new(data.slots));
            }
        }
        Ok(book.build())
    }

    /// The slot kind each unit type's inventory fills; an error for a kind the mode does not
    /// declare.
    pub fn groups(cx: &BookCx<'_>) -> Result<ById<UnitType, UseGroup>, BookError> {
        let kinds = &cx.book::<SlotKindBook>()?.0;
        let mut book = ByIdBuilder::default();
        for unit in cx.standing() {
            let Some(data) = unit.data.section::<InventoryData>() else {
                continue;
            };
            let kind = kinds.names().named(data.kind.as_str()).ok_or_else(|| {
                let at = BookPlace::UnitType(unit.place());
                let name = UnknownName::new(SlotKind::NAMES, &data.kind);
                BookError::unknown(unit.package, at, name)
            })?;
            book.set(unit.unit_type, UseGroup::new(kind));
        }
        Ok(book.build())
    }

    /// Adds the empty slots of each inventory to its unit type's slots, of its slot kind.
    pub(crate) fn type_slots(
        cx: &BookCx<'_>,
        slots: &mut ById<UnitType, ActionSlots>,
    ) -> Result<(), BookError> {
        let inventories = cx.book::<ById<UnitType, Self>>()?;
        let groups = cx.book::<ById<UnitType, UseGroup>>()?;
        let mut built = mem::take(slots).reopen();
        for unit in cx.standing() {
            let (Some(inventory), Some(&group)) =
                (inventories.get(unit.unit_type), groups.get(unit.unit_type))
            else {
                continue;
            };
            let held = built.take(unit.unit_type);
            let held = held.unwrap_or_else(|| ActionSlots::new([]));
            built.set(unit.unit_type, inventory.extend_slots(held, group));
        }
        *slots = built.build();
        Ok(())
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use crate::inventory::{Inventory, ItemStack};

    impl Inventory {
        /// Puts `carried` in `slot`, an empty one, as a restore writes a stack: for a test that
        /// checks a written inventory.
        pub fn restore(&mut self, slot: u8, carried: ItemStack) {
            let slot = &mut self.slots[usize::from(slot)];
            debug_assert!(slot.is_none(), "an empty slot");
            *slot = Some(carried);
        }
    }
}
