use serde::{Deserialize, Serialize};

use crate::zero_hour::loss::state_drop_cause::StateDropCause;

/// The condition states of an object's draw module, or of its whole look, the import does not
/// convert, by the object's name, why, and their count.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct DroppedStates {
    pub object: String,
    pub cause: StateDropCause,
    pub states: usize,
}
