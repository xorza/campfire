use bevy_ecs::query::With;
use bevy_ecs::resource::Resource;
use bevy_ecs::system::{Local, Query, Res, ResMut, SystemParam};
use bevy_ecs::world::World;
use campfire_actions::{ActionBook, ActionKind, ActionSlots};
use campfire_declarations::Cache;
use campfire_players::{ModePlays, Player};
use campfire_sim::{EntityIndex, SimTick, StableId};
use campfire_units::PlayerUnits;
use campfire_values::ActionId;

use crate::start_checks::StartChecks;
use crate::start_cost::StartCost;

/// What the units of the players the mode plays may start as the tick begins: each train, research
/// and build whatever its cost, with whether its player affords it, by unit, then by action,
/// rising, as the order's own checks find them, which the mode reads (03-game-scripting.md, The mode reads what a player it plays may start). None in a match
/// whose mode plays no player, so a skirmish pays nothing.
#[derive(Resource, Debug, Default)]
pub(crate) struct PlayedStarts {
    starts: Vec<(StableId, ActionId, StartCost)>,
}

/// What the list reads besides the checks: the players the mode plays, their units, each unit's
/// slots, the actions, and the tick.
#[derive(SystemParam)]
pub(crate) struct PlayedReads<'w, 's> {
    players: Query<'w, 's, &'static Player, With<ModePlays>>,
    units: PlayerUnits<'w, 's>,
    slots: Query<'w, 's, &'static ActionSlots>,
    index: Res<'w, EntityIndex>,
    book: Res<'w, ActionBook>,
    tick: Res<'w, SimTick>,
}

impl PlayedStarts {
    /// Lists what the units of each player the mode plays may start in this tick, as the last tick
    /// left them.
    pub(crate) fn refresh(
        mut list: ResMut<'_, Self>,
        reads: PlayedReads<'_, '_>,
        checks: StartChecks<'_, '_>,
        mut owned: Local<'_, Vec<StableId>>,
    ) {
        let PlayedReads {
            players,
            units,
            slots,
            index,
            book,
            tick,
        } = reads;
        list.starts.clear();
        let now = tick.start();
        for player in &players {
            units.owned(player.player_slot(), &mut owned);
            for &id in &*owned {
                let Some(unit_slots) = index.get(id).and_then(|entity| slots.get(entity).ok())
                else {
                    continue;
                };
                for (at, slot) in unit_slots.indexed() {
                    let Some(action) = slot.action else {
                        continue;
                    };
                    let starts = book.get(action).is_some_and(|spec| {
                        matches!(
                            spec.kind,
                            ActionKind::Train | ActionKind::Research | ActionKind::Build
                        )
                    });
                    if !starts {
                        continue;
                    }
                    if let Some(cost) = checks.may_start(id, at, now) {
                        list.starts.push((id, action, cost));
                    }
                }
            }
        }
        // The players come in no order, so their units' starts are sorted at the end.
        list.starts.sort_unstable();
    }

    /// The list, by unit, rising, then by action.
    pub(crate) fn starts(&self) -> &[(StableId, ActionId, StartCost)] {
        &self.starts
    }
}

impl Cache for PlayedStarts {
    fn installed(_: &World) -> Option<Self> {
        Some(Self::default())
    }

    fn clear(&mut self) {
        self.starts.clear();
    }
}
