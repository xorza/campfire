use bevy_ecs::world::World;
use campfire_actions::{ActionBook, ActionSlots, Cooldowns, Cut, SlotSelect, SlotTimes};
use campfire_script::{Effect, EffectKind, Frame};
use campfire_sim::{SimWorld, StableId};
use campfire_values::ActionId;

/// A change to units' cooldowns or ranks that a call queued.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum AbilitiesEffect {
    /// `cut` off the cooldown of each of the unit's slots that `slots` picks.
    CutCooldown {
        unit: StableId,
        slots: SlotSelect,
        cut: Cut,
    },
    /// A charge more of the unit's action `action`, which it holds and which has charges.
    AddCharge { unit: StableId, action: ActionId },
    /// A rank more of the ability in the unit's slot `slot`, which has a rank above its rank.
    Learn { unit: StableId, slot: u8 },
    /// The cooldown of each cast of the unit's slots that `slots` picks starts again.
    Recharge { unit: StableId, slots: SlotSelect },
}

impl Effect for AbilitiesEffect {
    const KIND: EffectKind = EffectKind::Change;

    fn apply(self, world: &mut World, frame: &mut Frame) {
        let now = frame.now();
        let unit = match self {
            Self::CutCooldown { unit, .. }
            | Self::AddCharge { unit, .. }
            | Self::Learn { unit, .. }
            | Self::Recharge { unit, .. } => unit,
        };
        let Some(entity) = world.entity_of(unit) else {
            return;
        };
        match self {
            Self::CutCooldown {
                slots: select, cut, ..
            } => {
                Cooldowns::with(world, entity, |slots, mut cooldowns| {
                    cooldowns.cut(slots, select, cut, now);
                })
                .expect("a unit the view held with the ability has slots");
            }
            Self::AddCharge { action, .. } => {
                let book = world.resource::<ActionBook>().clone();
                let mut held = world.entity_mut(entity);
                let (slots, mut times) = held
                    .get_components_mut::<(&ActionSlots, &mut SlotTimes)>()
                    .expect("a unit the view held with the ability has slots");
                times.add_charge(slots, action, &book);
            }
            Self::Recharge { slots: select, .. } => {
                let book = world.resource::<ActionBook>().clone();
                Cooldowns::with(world, entity, |slots, mut cooldowns| {
                    cooldowns.restart(slots, &book, select, now);
                });
            }
            Self::Learn { slot, .. } => {
                world
                    .get_mut::<ActionSlots>(entity)
                    .expect("a unit the view held the slot of has slots")
                    .learn(slot);
            }
        }
    }
}
