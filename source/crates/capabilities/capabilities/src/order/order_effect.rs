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

/// The order as one of its units takes it: its owner, the action slot of the unit's the directive
/// names, if it names one, the unit, and the directive, of that slot and of the place its search
/// found for the unit.
#[derive(Debug, Clone, Copy)]
struct UnitTakes {
    player_slot: PlayerSlot,
    action_slot: Option<u8>,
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
            package: ctx.frame().running().package(),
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
/// lives, and, of one that names a slot, for each action slot its units hold the action in, and
/// for each directive its units took, as each runs its own search of a build's place, to those
/// units, rising, which the next Inputs stage reads after the players' commands; a unit that died
/// or is gone, that no player owns or that holds no such action takes none. A command past the
/// most the queue holds is refused, and counted.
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
                    action_slot: None,
                };
                let directive = self.directive.clone().map_refs(&mut refs).ok()?;
                Some(UnitTakes {
                    player_slot: owner.player_slot(),
                    action_slot: refs.action_slot,
                    id,
                    directive,
                })
            })
            .collect();
        let mut body = Vec::new();
        let mut units = Vec::with_capacity(taken.len());
        UnitTakes::commands(&mut taken, &mut units, |player_slot, directive, units| {
            body.clear();
            directive.encode_into(&mut body);
            let pushed = world.resource_mut::<ScriptedCommands>().push(
                player_slot,
                directive.capability(),
                units,
                &body,
            );
            if pushed.is_err() {
                world.resource_mut::<RefusedScriptedCommands>().count();
            }
        });
    }
}

impl UnitTakes {
    /// Sends, through `send`, each command `taken` makes: of each owner, then each action slot,
    /// then each directive, the groups in the order of their first unit, to its units, rising,
    /// each once, gathered in `units`. A run of one owner and one slot finds a unit's group by a
    /// scan of the units before it, as a mode orders few units at once.
    fn commands(
        taken: &mut Vec<Self>,
        units: &mut Vec<StableId>,
        mut send: impl FnMut(PlayerSlot, Directive, &[StableId]),
    ) {
        taken.sort_unstable_by_key(|unit| (unit.player_slot, unit.action_slot, unit.id));
        taken.dedup_by_key(|unit| unit.id);
        let run_of =
            |a: &Self, b: &Self| (a.player_slot, a.action_slot) == (b.player_slot, b.action_slot);
        for run in taken.chunk_by(run_of) {
            for (at, first) in run.iter().enumerate() {
                if run[..at]
                    .iter()
                    .any(|unit| unit.directive == first.directive)
                {
                    continue;
                }
                units.clear();
                let group = run[at..]
                    .iter()
                    .filter(|unit| unit.directive == first.directive);
                units.extend(group.map(|unit| unit.id));
                send(first.player_slot, first.directive, units);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use campfire_codec::Binary;
    use campfire_math::Num;
    use campfire_orders::OrdersDirective;
    use campfire_units::GroundPoint;

    use super::*;

    #[test]
    fn a_command_goes_to_each_owner_slot_and_directive_its_units_took() {
        let id = |value: u8| -> StableId { Binary::decode(&[value]).unwrap() };
        let to = |x| {
            Directive::Orders(OrdersDirective::Move {
                to: GroundPoint {
                    x: Num::int(x),
                    z: Num::ZERO,
                },
            })
        };
        let [first, second] = [0, 1].map(PlayerSlot::new);
        let takes = |player_slot, action_slot, unit, x| UnitTakes {
            player_slot,
            action_slot,
            id: id(unit),
            directive: to(x),
        };
        // Units 1 and 3 of the first player took one place and unit 2 between them another, as
        // two builders' searches find two; unit 3 is named twice. Unit 4 of the first player takes
        // the order in another slot, and unit 5 is the second player's.
        let mut taken = vec![
            takes(second, Some(0), 5, 1),
            takes(first, Some(0), 3, 1),
            takes(first, Some(0), 2, 2),
            takes(first, Some(1), 4, 1),
            takes(first, Some(0), 1, 1),
            takes(first, Some(0), 3, 1),
        ];
        let mut sent = Vec::new();
        UnitTakes::commands(
            &mut taken,
            &mut Vec::new(),
            |player_slot, directive, units| {
                sent.push((player_slot, directive, units.to_vec()));
            },
        );
        assert_eq!(
            sent,
            [
                (first, to(1), vec![id(1), id(3)]),
                (first, to(2), vec![id(2)]),
                (first, to(1), vec![id(4)]),
                (second, to(1), vec![id(5)]),
            ]
        );
    }
}
