use campfire_math::Num;
use serde::{Deserialize, Serialize};

/// How a chassis on treads rides over a unit of a look that a crusher drives over, as Zero Hour's
/// `calcPhysicsXformTreads` rides the object its physics overlaps (02-engine-core.md, A type says how
/// it is ridden): `over`, up a ramp to its body's height and then on its top, or `flat`, on a
/// height of its own however near.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ridden {
    Over,
    Flat(Num),
}
