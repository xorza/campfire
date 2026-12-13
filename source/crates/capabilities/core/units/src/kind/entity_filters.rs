//! The query filters of the kinds of entity, so a system names a kind once, the way the kind's
//! markers say it.

use bevy_ecs::entity_disabling::Disabled;
use bevy_ecs::query::{Allow, Or, With, Without};

use crate::kind::firing_rider::FiringRider;
use crate::kind::seeing_rider::SeeingRider;
use crate::kind::unit_entity::UnitEntity;
use crate::kind::working_rider::WorkingRider;

/// Every unit, a delivery among them.
pub type UnitFilter = With<UnitEntity>;

/// The units that act: those in the world, and the riders that fire from their containers, which
/// the scan and the attacks name beside them (04-capabilities/combat.md, A container may let its
/// riders fire).
pub type Acting = (Allow<Disabled>, Or<(Without<Disabled>, With<FiringRider>)>);

/// The units that cast: those in the world, and the riders that work inside their containers,
/// which the casts and the channels name beside them (04-capabilities/interaction.md, A rider may
/// work inside).
pub type Casting = (Allow<Disabled>, Or<(Without<Disabled>, With<WorkingRider>)>);

/// The units `Casting` passes over: the riders that do not work inside, whose progress a cast's
/// pass reads alone, as the index of the resolves it shares with the attacks asks.
pub type NotCasting = (Allow<Disabled>, With<Disabled>, Without<WorkingRider>);

/// The units that see: those in the world, and the riders that see from their containers, which
/// vision names beside them (04-capabilities/interaction.md, A garrison's riders see from it).
pub type Sighted = (Allow<Disabled>, Or<(Without<Disabled>, With<SeeingRider>)>);
