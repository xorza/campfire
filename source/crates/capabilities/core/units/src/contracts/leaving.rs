use bevy_ecs::change_detection::{DetectChangesMut, Mut};
use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_sim::{SimComponent, StableId};
use campfire_states::{Replication, SentPredicted};
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::kind::unit_entity::UnitEntity;

/// How a walker leaves the unit it came out of: whether it walks out, passing through its team's
/// units until its body overlaps none or it stands, as Zero Hour's exit path may path through units
/// (04-capabilities/navigation.md, A new unit leaves its exit); and the unit it is inside, if any,
/// which the two pass through until their bodies part: the container that walks that let it out
/// (04-capabilities/navigation.md, A container stands still for the riders it lets out), or the
/// dock it gathers or delivers in, a body that stands (04-capabilities/navigation.md, A worker
/// inside its dock passes through it). The capability that puts it out sets it, and `navigation`
/// clears it: navigation's state, kept here, as `Destination` is, so a capability sets it with no
/// dependency on navigation.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Leaving {
    out: bool,
    from: Option<StableId>,
}

impl Leaving {
    /// Whether it walks out through its team's units.
    pub const fn walks_out(self) -> bool {
        self.out
    }

    /// The unit it is inside, while their bodies overlap.
    pub const fn container(self) -> Option<StableId> {
        self.from
    }

    /// Sets the walker of `leaving` to walk out, of the container `from` that walks, if one let
    /// it out.
    pub fn leave(leaving: &mut Mut<'_, Self>, from: Option<StableId>) {
        leaving.set_if_neq(Self { out: true, from });
    }

    /// Sets the walker of `leaving` inside `unit`, which the two pass through until their bodies
    /// part; its walk out stays as it was.
    pub fn enter(leaving: &mut Mut<'_, Self>, unit: StableId) {
        let out = leaving.out;
        leaving.set_if_neq(Self {
            out,
            from: Some(unit),
        });
    }

    /// Ends the walk out of the walker of `leaving`, which `out` says it still walks, and its pass
    /// through its container, which `parted` says it parted from.
    pub fn end(leaving: &mut Mut<'_, Self>, out: bool, parted: bool) {
        let Self { from, .. } = **leaving;
        leaving.set_if_neq(Self {
            out: leaving.out && out,
            from: from.filter(|_| !parted),
        });
    }
}

impl SimComponent for Leaving {
    const NAME: &'static str = "units.leaving";
    type Host = UnitEntity;

    // Any value holds on any unit that walks.
    fn check(&self, _: &World, _: Entity) -> bool {
        true
    }
}

impl Replication for Leaving {
    const KIND: DataKind = DataKind::Unit;
    type Sending = SentPredicted;
}
