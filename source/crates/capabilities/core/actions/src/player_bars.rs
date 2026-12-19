use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::resource::Resource;
use bevy_ecs::world::World;
use campfire_common::{DeclaredName, EnumIdents, NamedEnum, PlayerSlot};
use campfire_declarations::{Book, BookCx, BookError, Section, SectionTable};
use campfire_players::{CommandSource, Player, PlayersWorld};
use campfire_script::{ApiVersion, Status, enum_script_arg};
use campfire_sim::SimComponent;
use campfire_states::{Replication, SentOnChange};
use campfire_units::UnitTypeBook;
use campfire_values::{ActionId, EngineEnum, ScriptEnum, UnitType};
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::action_book::ActionBook;

/// What a player may not order of its units, on its entity, each once, in order: the mode's
/// scripts bar it and allow it again (04-capabilities/actions.md, A player may be barred from an
/// action). State, sent to its owner; a player of none barred yet may hold none.
#[derive(Component, Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PlayerBars(Vec<TypeBar>);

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

impl PlayerBars {
    /// Whether its player may not order `order` of a unit of `unit_type`.
    pub fn bars(&self, unit_type: UnitType, order: BarredOrder) -> bool {
        self.0.binary_search(&TypeBar { unit_type, order }).is_ok()
    }

    /// Whether `bars`, the order's player's, refuse an order of `source` of `order` to a unit of
    /// `unit_type`: the mode's own orders none does.
    pub fn refuse(
        bars: Option<&Self>,
        source: CommandSource,
        unit_type: UnitType,
        order: BarredOrder,
    ) -> bool {
        source == CommandSource::Player && bars.is_some_and(|bars| bars.bars(unit_type, order))
    }

    /// Bars `bar` from `player` when `barred`, else allows it again.
    pub(crate) fn set(world: &mut World, player: PlayerSlot, bar: TypeBar, barred: bool) {
        let entity = world
            .player_entity(player)
            .expect("a player of the session has its entity");
        let mut player = world.entity_mut(entity);
        if barred && !player.contains::<Self>() {
            player.insert(Self::default());
        }
        let Some(mut bars) = player.get_mut::<Self>() else {
            return;
        };
        match (bars.0.binary_search(&bar), barred) {
            (Err(at), true) => bars.0.insert(at, bar),
            (Ok(at), false) => {
                bars.0.remove(at);
            }
            (Ok(_), true) | (Err(_), false) => {}
        }
    }
}

impl SimComponent for PlayerBars {
    const NAME: &'static str = "actions.player_bars";
    type Host = Player;

    // Each once, in order, as `bars` finds them, of a type and an action of the match.
    fn check(&self, world: &World, _: Entity) -> bool {
        let types = world.resource::<UnitTypeBook>();
        let actions = world.resource::<ActionBook>();
        self.0.is_sorted_by(|a, b| a < b)
            && self.0.iter().all(|bar| {
                types.contains(bar.unit_type)
                    && match bar.order {
                        BarredOrder::Action(action) => actions.get(action).is_some(),
                        BarredOrder::Command(_) => true,
                    }
            })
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
pub struct StartBarBook(PlayerBars);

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
        Ok(Self(PlayerBars(bars)))
    }

    /// What a player starts with, none when no type bars any.
    pub(crate) fn at_start(&self) -> Option<PlayerBars> {
        (!self.0.0.is_empty()).then(|| self.0.clone())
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
            let mut bars: Vec<TypeBar> = bars.into_iter().collect();
            bars.sort_unstable();
            Self(bars)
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
        let refused =
            |source, unit_type, order| PlayerBars::refuse(Some(&bars), source, unit_type, order);
        let player = CommandSource::Player;
        assert!(refused(player, center, train));
        assert!(refused(player, center, sell));
        assert!(!refused(player, center, build));
        assert!(!refused(player, dozer, train));
        assert!(!refused(CommandSource::Mode, center, train));
        assert!(!PlayerBars::refuse(None, player, center, train));
    }
}
