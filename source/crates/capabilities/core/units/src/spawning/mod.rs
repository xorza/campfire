//! A unit's spawn: where, as which type and variation, and what runs as it comes.

pub(crate) mod cargoes;
pub(crate) mod new_unit_states;
#[cfg(feature = "internals")]
pub(crate) mod spawn;
pub(crate) mod spawn_at;
pub(crate) mod spawn_callbacks;
pub(crate) mod spawn_of;
pub(crate) mod spawn_point;
pub(crate) mod spawner;
pub(crate) mod type_lifespan;
pub(crate) mod variation;
pub(crate) mod variations;
