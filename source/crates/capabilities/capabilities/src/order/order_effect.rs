use bevy_ecs::system::SystemState;
use bevy_ecs::world::World;
use campfire_actions::ActionSlots;
use campfire_common::PlayerSlot;
use campfire_declarations::ServerForm;
use campfire_players::{RefusedScriptedCommands, ScriptedCommands};
use campfire_production::BuildPlaces;
use campfire_script::{ApiError, Checked, Ctx, Effect, EffectKind, Frame};
use campfire_sim::{EntityIndex, StableId};
use campfire_units::{Dead, Owner};

use crate::order::directive::Directive;
use crate::order::mode_refs::{ModeRefs, QueuedRefs, UnitRefs};
use crate::order::named_refs::NamedRefs;

/// An order a mode's call gave: the units it named, its directive, of none its player carries
/// out, and whether it searches a build's place, which each of its builders runs
/// (04-capabilities/control.md, A mode orders units as their owner does).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OrderEffect {
    pub(crate) units: Vec<StableId>,
    pub(crate) directive: Directive<QueuedRefs>,
    pub(crate) searches: bool,
}

/// The order as one of its units takes it: its owner, the slot of the unit's the directive names,
/// if it names one, the unit, and the directive, of that slot.
#[derive(Debug, Clone, Copy)]
struct UnitTakes {
    player_slot: PlayerSlot,
    slot: Option<u8>,
    id: StableId,
    directive: Directive,
}

impl OrderEffect {
    /// `ctx.order` of the mode: queues the order `directive` to `units`; a directive its player
    /// carries out, or one that names what a mode's order does not resolve, as `ModeRefs` takes
    /// it, fails the call.
    pub(crate) fn give(
        ctx: &Ctx,
        units: Vec<StableId>,
        directive: Directive<NamedRefs>,
    ) -> Checked<()> {
        if directive.is_players() {
            return Err(ApiError::NotAModeDirective.fail().into());
        }
        let mut refs = ModeRefs {
            view: ctx.view(),
            package: ctx.frame().package(),
            searches: false,
        };
        let directive = directive.map_refs(&mut refs).map_err(ApiError::fail)?;
        ctx.queue(Self {
            units,
            directive,
            searches: refs.searches,
        })
    }
}

/// As the call ends: a command of the directive for each player that owns one of its units that
/// lives, and, of one that names a slot, for each slot its units hold the action in, to those
/// units, rising, the players in slot order, which the next Inputs stage reads after the players'
/// commands; a unit that died or is gone, that no player owns or that holds no such action takes
/// none. A command past the most the queue holds is refused, and counted.
impl Effect for OrderEffect {
    const KIND: EffectKind = EffectKind::Change;

    fn apply(self, world: &mut World, _: &mut Frame) {
        debug_assert!(
            !self.directive.is_players(),
            "a mode's order goes to its units"
        );
        // Only an order that searches a place reads the places of builds, whose state an order
        // makes once: a mode's orders are few each tick, and few of them builds.
        let mut places = self
            .searches
            .then(|| SystemState::<BuildPlaces<'_, '_, ServerForm>>::new(world));
        let places = places.as_mut().map(|state| {
            (state.get(world)).expect("a match of builds holds what their places read")
        });
        let index = world.resource::<EntityIndex>();
        let mut taken: Vec<UnitTakes> = (self.units.iter())
            .filter_map(|&id| {
                let unit = world.entity(index.get(id)?);
                let owner = unit.get::<Owner>().filter(|_| !unit.contains::<Dead>())?;
                let mut refs = UnitRefs {
                    unit: id,
                    slots: unit.get::<ActionSlots>(),
                    places: places.as_ref(),
                    slot: None,
                };
                let directive = self.directive.clone().map_refs(&mut refs).ok()?;
                Some(UnitTakes {
                    player_slot: owner.player_slot(),
                    slot: refs.slot,
                    id,
                    directive,
                })
            })
            .collect();
        taken.sort_unstable_by_key(|unit| (unit.player_slot, unit.slot, unit.id));
        taken.dedup_by_key(|unit| unit.id);
        let mut body = Vec::new();
        let mut units = Vec::with_capacity(taken.len());
        for group in taken.chunk_by(|a, b| (a.player_slot, a.slot) == (b.player_slot, b.slot)) {
            units.clear();
            units.extend(group.iter().map(|unit| unit.id));
            body.clear();
            let directive = group[0].directive;
            directive.encode_into(&mut body);
            let pushed = world.resource_mut::<ScriptedCommands>().push(
                group[0].player_slot,
                directive.capability(),
                &units,
                &body,
            );
            if pushed.is_err() {
                world.resource_mut::<RefusedScriptedCommands>().count();
            }
        }
    }
}
