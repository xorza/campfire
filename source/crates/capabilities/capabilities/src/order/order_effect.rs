use bevy_ecs::world::World;
use campfire_common::PlayerSlot;
use campfire_players::{RefusedScriptedCommands, ScriptedCommands};
use campfire_script::{ApiError, Checked, Ctx, Effect, EffectKind, Frame};
use campfire_sim::{EntityIndex, StableId};
use campfire_units::{Dead, Owner};

use crate::order::directive::Directive;
use crate::order::mode_refs::ModeRefs;
use crate::order::named_refs::NamedRefs;

/// An order a mode's call gave: the units it named, and its directive, of none its player carries
/// out (04-capabilities/control.md, A mode orders units as their owner does).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OrderEffect {
    pub(crate) units: Vec<StableId>,
    pub(crate) directive: Directive,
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
        let mut refs = ModeRefs { view: ctx.view() };
        let directive = directive.map_refs(&mut refs).map_err(ApiError::fail)?;
        ctx.queue(Self { units, directive })
    }
}

/// As the call ends: a command of the directive for each player that owns one of its units that
/// lives, to those units, rising, the players in slot order, which the next Inputs stage reads
/// after the players' commands; a unit that died or is gone, or that no player owns, takes none.
/// A command past the most the queue holds is refused, and counted.
impl Effect for OrderEffect {
    const KIND: EffectKind = EffectKind::Change;

    fn apply(self, world: &mut World, _: &mut Frame) {
        debug_assert!(
            !self.directive.is_players(),
            "a mode's order goes to its units"
        );
        let index = world.resource::<EntityIndex>();
        let mut owned: Vec<(PlayerSlot, StableId)> = (self.units.iter())
            .filter_map(|&id| {
                let unit = world.entity(index.get(id)?);
                let owner = unit.get::<Owner>().filter(|_| !unit.contains::<Dead>())?;
                Some((owner.player_slot(), id))
            })
            .collect();
        owned.sort_unstable();
        owned.dedup();
        let mut body = Vec::new();
        self.directive.encode_into(&mut body);
        let mut units = Vec::with_capacity(owned.len());
        for players in owned.chunk_by(|a, b| a.0 == b.0) {
            units.clear();
            units.extend(players.iter().map(|&(_, id)| id));
            let pushed = world.resource_mut::<ScriptedCommands>().push(
                players[0].0,
                self.directive.capability(),
                &units,
                &body,
            );
            if pushed.is_err() {
                world.resource_mut::<RefusedScriptedCommands>().count();
            }
        }
    }
}
