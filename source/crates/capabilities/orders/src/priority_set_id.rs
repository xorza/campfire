use serde::{Deserialize, Serialize};

/// The id of a set of target priorities, which the mode's scripts number from 0
/// (04-capabilities/control.md, A unit may rank its targets by a set of priorities).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PrioritySetId(u8);

impl PrioritySetId {
    /// How many sets a match holds, as Zero Hour's `MAX_ATTACK_PRIORITIES`.
    pub const COUNT: usize = 256;

    /// The id of the number `id`, none past the `COUNT` sets a match holds.
    pub fn from_int(id: i64) -> Option<Self> {
        u8::try_from(id).ok().map(Self)
    }

    /// Its place among the sets, below `COUNT`.
    pub(crate) const fn index(self) -> usize {
        self.0 as usize
    }
}
