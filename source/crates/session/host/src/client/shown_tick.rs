use bevy_ecs::resource::Resource;
use campfire_common::Tick;
use campfire_math::Num;

/// The instant of the match a client draws the units it only receives at: the interpolation
/// timeline's, which trails the newest state the client received by its delay, through the match
/// clock; none while the timeline has not synced, or while the client neither plays nor watches
/// (02-engine-core.md, A received unit is drawn on the interpolation timeline).
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ShownTick(Option<ShownAt>);

/// An instant between two states of the match: the sim tick the earlier one stands before, as a
/// received state's tick does ([`ReceivedTick`](crate::ReceivedTick)), and the share of the way
/// to the next, at least 0 and below 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShownAt {
    tick: Tick,
    share: Num,
}

impl ShownTick {
    pub const fn new(at: Option<ShownAt>) -> Self {
        Self(at)
    }

    pub const fn get(self) -> Option<ShownAt> {
        self.0
    }
}

impl ShownAt {
    /// The instant `share` of the way from the state before `tick` to the next.
    pub fn new(tick: Tick, share: Num) -> Self {
        assert!(share >= Num::ZERO, "a share is at least 0: {share}");
        assert!(share < Num::ONE, "a share is below 1: {share}");
        Self { tick, share }
    }

    pub const fn tick(self) -> Tick {
        self.tick
    }

    pub const fn share(self) -> Num {
        self.share
    }
}
