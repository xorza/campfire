use std::fmt;

use bevy_ecs::entity_disabling::Disabled;
use bevy_ecs::query::{Allow, Without};
use bevy_ecs::resource::Resource;
use bevy_ecs::system::{Query, Res, SystemParam, SystemState};
use bevy_ecs::world::{Mut, World};
use campfire_common::Ticks;
use campfire_declarations::{Role, Scratch};
use campfire_sim::{EntityIndex, StableId, TickClock, Unpredicted};
use campfire_units::Dead;
use campfire_values::ModifierId;

use crate::application::{Adding, ApplyAt};
use crate::applier::Applier;
use crate::carried_mut::CarriedMut;
use crate::given_params::GivenParams;
use crate::modifier_book::ModifierBook;
use crate::modifier_dues::ModifierIndexes;
use crate::modifier_params::ModifierParams;
use crate::modifiers::Modifiers;
use crate::modifiers::modifier_clocks::ModifierClocks;

/// A modifier an effect adds: `id` on `target`, from `applier`, for `duration` when a call names
/// one, with the params a call gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ModifierAdd {
    pub(crate) target: StableId,
    pub(crate) id: ModifierId,
    pub(crate) applier: Applier,
    pub(crate) duration: Option<Ticks>,
    pub(crate) given: GivenParams,
}

/// What an added modifier reads of the match and writes: the book, the params and the units
/// they read from, the tick and its rate, and the living units' modifiers, those a predicting
/// client holds as the server sent them and those of a unit out of the world, as a rider, among
/// them: its timers wait and catch up on its first tick out (04-capabilities/interaction.md, A
/// rider's timers wait and catch up).
#[derive(SystemParam, Debug)]
pub(crate) struct ModifierAdds<'w, 's> {
    book: Res<'w, ModifierBook>,
    params: ModifierParams<'w, 's>,
    clock: TickClock<'w>,
    index: Res<'w, EntityIndex>,
    carriers: Query<
        'w,
        's,
        (&'static mut Modifiers, &'static mut ModifierClocks),
        (Without<Dead>, Allow<Unpredicted>, Allow<Disabled>),
    >,
    indexes: ModifierIndexes<'w>,
}

/// The one route that adds a modifier to a unit, for a call's effect and for a module that holds
/// the world alone, as a research or a spawn's hook (04-capabilities/stats.md, One route adds a
/// modifier): `ModifierAdds` with its queries made as the first add needs them and kept between
/// adds, so an add writes its instance straight into its carrier's buffers. Scratch that holds
/// nothing of a tick.
#[derive(Resource, Default)]
pub(crate) struct HeldModifierAdds(Option<SystemState<ModifierAdds<'static, 'static>>>);

impl HeldModifierAdds {
    /// Adds `add` in `world`: its numbers resolve now, its params read from the param book, of
    /// its source as it is now; nothing is added to a dead or gone unit, or one that carries no
    /// modifiers.
    pub(crate) fn add(world: &mut World, add: ModifierAdd) {
        world.resource_scope(|world, mut held: Mut<'_, Self>| held.add_in(world, add));
    }

    fn add_in(&mut self, world: &mut World, add: ModifierAdd) {
        let state = self.0.get_or_insert_with(|| SystemState::new(world));
        let ModifierAdds {
            book,
            params,
            clock,
            index,
            mut carriers,
            mut indexes,
        } = state
            .get_mut(world)
            .expect("the adds of modifiers are always valid");
        let Some(entity) = index.get(add.target) else {
            return;
        };
        let Ok((modifiers, clocks)) = carriers.get_mut(entity) else {
            return;
        };
        let at = ApplyAt {
            now: clock.start(),
            tick_rate: clock.rate(),
            params: params.book(),
        };
        let source = add.applier.source.and_then(|source| params.source(source));
        let adding = Adding {
            id: add.id,
            applier: add.applier,
            source: source.as_ref(),
            duration: add.duration,
            given: add.given,
        };
        let dues = indexes.of(add.target, entity);
        CarriedMut::new(modifiers, clocks, dues).add(&book, at, adding);
    }
}

impl Scratch for HeldModifierAdds {
    fn installed(_: &Role) -> Option<Self> {
        Some(Self::default())
    }

    fn is_clear(&self) -> bool {
        true
    }
}

impl fmt::Debug for HeldModifierAdds {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("HeldModifierAdds").finish_non_exhaustive()
    }
}
