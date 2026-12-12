use campfire_math::Distance;
use serde::{Deserialize, Serialize};

/// An attack's `assist`: the meters about its attacker's center within which each shot at a unit
/// calls its attacker's allies for help (projectiles-that-can-be-shot.md, An attack may ask for
/// help).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AssistData {
    pub range: Distance,
}
