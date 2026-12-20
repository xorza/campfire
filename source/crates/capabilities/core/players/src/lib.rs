//! The players: the match's and the players' entities, their resources, their commands, and
//! their part of a script call.

// A float's rounding and its NaNs differ by target and by a thread's flags, so the sim computes
// in none (07-determinism-core.md, One step: an `i128`, rounded once).
#![warn(clippy::float_arithmetic)]

mod bot_plays;
mod capability_directive;
mod command_source;
mod commanded_units;
mod dropped_orders;
mod gain_kind;
mod held_at_start;
mod held_out;
mod match_entity;
mod mode_plays;
mod on_match;
mod order_units;
mod ordered_units;
mod out_of_play;
mod person_players;
mod player;
mod player_resources;
mod player_rows;
mod players;
mod players_call;
mod players_world;
mod refused_scripted_commands;
mod resource_amount;
mod resource_book;
mod resources_data;
mod scripted_commands;
mod select;
mod tick_commands;
mod tick_selects;

pub use crate::capability_directive::CapabilityDirective;
pub use crate::command_source::CommandSource;
pub use crate::commanded_units::CommandedUnits;
pub use crate::dropped_orders::{DroppedOrder, DroppedOrders};
pub use crate::gain_kind::GainKind;
pub use crate::held_at_start::{PlayerSlotHolder, StartingPlayerSlot};
pub use crate::held_out::HeldOut;
pub use crate::match_entity::MatchEntity;
pub use crate::mode_plays::ModePlays;
pub use crate::on_match::OnMatch;
pub use crate::order_units::OrderUnits;
pub use crate::ordered_units::OrderedUnits;
pub use crate::out_of_play::OutOfPlay;
pub use crate::person_players::PersonPlayers;
pub use crate::player::Player;
pub use crate::player_resources::PlayerResources;
pub use crate::player_rows::{PlayerRows, PlayerRowsMut};
pub use crate::players::{Players, PlayersSystems};
pub use crate::players_call::PlayersCall;
pub use crate::players_world::PlayersWorld;
pub use crate::refused_scripted_commands::RefusedScriptedCommands;
pub use crate::resource_amount::ResourceAmount;
pub use crate::resource_book::ResourceBook;
pub use crate::resources_data::ResourcesData;
pub use crate::scripted_commands::{ScriptedCommands, ScriptedCommandsFull};
pub use crate::select::{Select, Selecting};
pub use crate::tick_commands::{TickCommand, TickCommands};
pub use crate::tick_selects::TickSelects;
