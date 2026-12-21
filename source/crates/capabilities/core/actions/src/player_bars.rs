use bevy_ecs::change_detection::Mut;
use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::resource::Resource;
use bevy_ecs::world::World;
use campfire_common::{DeclaredName, EnumIdents, NamedEnum, PlayerSlot};
use campfire_declarations::{Book, BookCx, BookError, Section, SectionTable};
use campfire_names::Filter;
use campfire_players::{CommandSource, Player, PlayersWorld};
use campfire_script::{ApiVersion, Status, enum_script_arg};
use campfire_sim::SimComponent;
use campfire_states::{Replication, SentOnChange};
use campfire_units::UnitTypeBook;
use campfire_values::{ActionId, EngineEnum, RelationSet, ScriptEnum, UnitType};
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::action_book::ActionBook;

/// What a player may not order of its units, on its entity: each order of a type, once, in
/// order, and each filter of the units it may not make, once, in the order the mode barred them;
/// the mode's scripts bar each and allow it again (04-capabilities/actions.md, A player may be
/// barred from an action; 04-capabilities/actions.md, A player may be barred from making units).
/// State, sent to its owner; a player of none barred yet may hold none.
#[derive(Component, Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerBars {
    types: Vec<TypeBar>,
    making: Vec<MakingBar>,
}

/// A bar of making the units a filter selects by their types' own tags: the filter, and the
/// trains and builds of the match of a type it selects, each once, in order, as a load fixed them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MakingBar {
    filter: Filter,
    actions: Box<[ActionId]>,
}

impl MakingBar {
    /// The bar of `filter`, one of tags alone, of `actions`, the trains and builds of a type it
    /// selects.
    pub fn new(filter: Filter, actions: impl IntoIterator<Item = ActionId>) -> Self {
        assert_eq!(
            filter.relations(),
            RelationSet::All,
            "a filter of tags alone"
        );
        let mut actions: Vec<ActionId> = actions.into_iter().collect();
        actions.sort_unstable();
        actions.dedup();
        Self {
            filter,
            actions: actions.into(),
        }
    }

    /// Whether it bars `action`.
    fn bars(&self, action: ActionId) -> bool {
        self.actions.binary_search(&action).is_ok()
    }
}

/// One thing a player may not order of the units of a type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct TypeBar {
    pub unit_type: UnitType,
    pub order: BarredOrder,
}

/// What an order asks that a bar may name: an action in one of the unit's slots, or a command any
/// unit may take.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum BarredOrder {
    Action(ActionId),
    Command(UnitCommand),
}

/// A command of no slot that a bar may name.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Serialize,
    Deserialize,
    EnumIdents,
    NamedEnum,
)]
pub enum UnitCommand {
    AttackMove,
    /// A guard of a point or a region, whatever it takes.
    Guard,
    Sell,
}

/// Whether a change bars an order, or allows it again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarChange {
    Bar,
    Allow,
}

impl PlayerBars {
    /// Whether its player may not order `order` of a unit of `unit_type`: a bar of the type names
    /// it, or it is a train or a build of a unit a bar of making selects.
    pub fn bars(&self, unit_type: UnitType, order: BarredOrder) -> bool {
        self.types
            .binary_search(&TypeBar { unit_type, order })
            .is_ok()
            || match order {
                BarredOrder::Action(action) => self.making.iter().any(|bar| bar.bars(action)),
                BarredOrder::Command(_) => false,
            }
    }

    /// Whether they, the order's player's, refuse an order of `source` of `order` to a unit of
    /// `unit_type`: the mode's own orders they never do.
    pub fn refuses(&self, source: CommandSource, unit_type: UnitType, order: BarredOrder) -> bool {
        source == CommandSource::Player && self.bars(unit_type, order)
    }

    /// Bars `bar` from `player`, or allows it again, as `change` says.
    pub(crate) fn set(world: &mut World, player: PlayerSlot, bar: TypeBar, change: BarChange) {
        let Some(mut bars) = Self::of_player(world, player, change) else {
            return;
        };
        match (bars.types.binary_search(&bar), change) {
            (Err(at), BarChange::Bar) => bars.types.insert(at, bar),
            (Ok(at), BarChange::Allow) => {
                bars.types.remove(at);
            }
            (Ok(_), BarChange::Bar) | (Err(_), BarChange::Allow) => {}
        }
    }

    /// Bars `player` from making what `bar` selects, or allows the bar of its filter again, as
    /// `change` says: a filter barred already stays as it was.
    pub fn set_making(world: &mut World, player: PlayerSlot, bar: MakingBar, change: BarChange) {
        let Some(mut bars) = Self::of_player(world, player, change) else {
            return;
        };
        let held = bars
            .making
            .iter()
            .position(|held| held.filter == bar.filter);
        match (held, change) {
            (None, BarChange::Bar) => bars.making.push(bar),
            (Some(at), BarChange::Allow) => {
                bars.making.remove(at);
            }
            (Some(_), BarChange::Bar) | (None, BarChange::Allow) => {}
        }
    }

    /// The bars of `player`, made for a bar when it holds none, and none for an allow when it
    /// holds none, which has nothing to allow.
    fn of_player(
        world: &mut World,
        player: PlayerSlot,
        change: BarChange,
    ) -> Option<Mut<'_, Self>> {
        let entity = world
            .player_entity(player)
            .expect("a player of the session has its entity");
        let mut player = world.entity_mut(entity);
        if change == BarChange::Bar && !player.contains::<Self>() {
            player.insert(Self::default());
        }
        player.into_mut::<Self>()
    }
}

impl SimComponent for PlayerBars {
    const NAME: &'static str = "actions.player_bars";
    type Host = Player;

    // Each bar of a type once, in order, as `bars` finds them, of a type and an action of the
    // match; each bar of making once, of tags alone, its actions the match's, in order.
    fn check(&self, world: &World, _: Entity) -> bool {
        let types = world.resource::<UnitTypeBook>();
        let actions = world.resource::<ActionBook>();
        let made = |bar: &MakingBar| {
            bar.filter.relations() == RelationSet::All
                && bar.actions.is_sorted_by(|a, b| a < b)
                && bar
                    .actions
                    .iter()
                    .all(|&action| actions.get(action).is_some())
        };
        let once = self.making.iter().enumerate().all(|(at, bar)| {
            self.making[..at]
                .iter()
                .all(|held| held.filter != bar.filter)
        });
        self.types.is_sorted_by(|a, b| a < b)
            && self.types.iter().all(|bar| {
                types.contains(bar.unit_type)
                    && match bar.order {
                        BarredOrder::Action(action) => actions.get(action).is_some(),
                        BarredOrder::Command(_) => true,
                    }
            })
            && once
            && self.making.iter().all(made)
    }
}

impl Replication for PlayerBars {
    const KIND: DataKind = DataKind::PlayerBars;
    type Sending = SentOnChange;
}

/// `UnitCommand::Sell` and the others in scripts.
impl ScriptEnum for UnitCommand {
    const ENUM: EngineEnum = EngineEnum::new("UnitCommand");
    const SCRIPT_NAMES: &'static [&'static str] = &Self::IDENTS;
}

enum_script_arg!(UnitCommand);

/// A unit type's `barred`: the actions of its package no player may order of it until a script of
/// the mode allows one (04-capabilities/actions.md, A player may be barred from an action).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct TypeBarredData(pub Vec<DeclaredName>);

impl Section for TypeBarredData {
    const TABLE: SectionTable = SectionTable::UnitType;
    const KEY: &'static str = "barred";
    const STATUS: Status = Status::Runs(ApiVersion::FIRST);
}

/// What every player is barred from as the match starts: each unit type's `barred`.
#[derive(Resource, Debug, Default)]
#[component(immutable)]
pub(crate) struct StartBarBook(PlayerBars);

impl StartBarBook {
    /// The bars of each type that stands, in order; an error for an action its package does not
    /// have.
    pub(crate) fn build(cx: &BookCx<'_>) -> Result<Self, BookError> {
        let actions = cx.book::<ActionBook>()?;
        let mut bars = Vec::new();
        for unit in cx.standing() {
            let Some(TypeBarredData(barred)) = unit.data.section() else {
                continue;
            };
            for id in barred {
                let action = actions
                    .names()
                    .try_named((unit.package, id.as_str()))
                    .map_err(|name| unit.at().unknown(name))?;
                bars.push(TypeBar {
                    unit_type: unit.unit_type,
                    order: BarredOrder::Action(action),
                });
            }
        }
        bars.sort_unstable();
        bars.dedup();
        Ok(Self(PlayerBars {
            types: bars,
            making: Vec::new(),
        }))
    }

    /// What a player starts with, none when no type bars any.
    pub(crate) fn at_start(&self) -> Option<PlayerBars> {
        (!self.0.types.is_empty()).then(|| self.0.clone())
    }
}

impl Book for StartBarBook {
    const SCRIPTS_ONLY: bool = false;
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use super::*;

    impl PlayerBars {
        /// The bars of `bars`, as a test of what reads a player's gives them.
        pub fn of(bars: impl IntoIterator<Item = TypeBar>) -> Self {
            let mut types: Vec<TypeBar> = bars.into_iter().collect();
            types.sort_unstable();
            Self {
                types,
                making: Vec::new(),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use campfire_values::NameId;

    use super::*;

    #[test]
    fn a_bar_refuses_its_players_order_of_its_type_and_none_of_the_modes() {
        let [center, dozer] = [0, 1].map(UnitType::at);
        let [train, build] = [0, 1].map(|at| BarredOrder::Action(ActionId::at(at)));
        let sell = BarredOrder::Command(UnitCommand::Sell);
        let bars = PlayerBars::of([sell, train].map(|order| TypeBar {
            unit_type: center,
            order,
        }));
        let refused = |source, unit_type, order| bars.refuses(source, unit_type, order);
        let player = CommandSource::Player;
        assert!(refused(player, center, train));
        assert!(refused(player, center, sell));
        assert!(!refused(player, center, build));
        assert!(!refused(player, dozer, train));
        assert!(!refused(CommandSource::Mode, center, train));
    }
}
