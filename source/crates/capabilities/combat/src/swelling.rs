use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::lifecycle::Insert;
use bevy_ecs::observer::On;
use bevy_ecs::system::Query;
use bevy_ecs::world::World;
use campfire_common::Tick;
use campfire_sim::SimComponent;
use campfire_states::{Replication, SentOnChange};
use campfire_units::{Lifespan, UnitEntity};
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::swell::{Swell, SwellShare};

/// The clock of a unit's swell, a part of each unit of a type of a swelling pulse, which its
/// clients draw its width by (04-capabilities/combat.md, A pulse may swell): the tick its swelling
/// pulses first fire, from which it grows, and the end of its timed life, if it has one, before
/// which it shrinks, which its insert observer of the life keeps, as the life comes or a drive cuts
/// it.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Swelling {
    start: Tick,
    ends: Option<Tick>,
}

impl Swelling {
    /// A swell that grows from `start`, of no end yet.
    pub const fn start(start: Tick) -> Self {
        Self { start, ends: None }
    }

    /// The tick it grows from.
    pub const fn starts(self) -> Tick {
        self.start
    }

    /// The end of its unit's timed life, which it shrinks before.
    pub const fn ends(self) -> Option<Tick> {
        self.ends
    }

    /// The share of its rings at `now` of `swell`, which its clients draw its width by.
    pub fn share(self, swell: Swell, now: Tick) -> SwellShare {
        swell.share(self.start, self.ends, now)
    }

    /// Takes the end of the timed life inserted on a swelling unit: an observer of `Lifespan`'s
    /// insert, a spawn's, a cut's and a restore's alike.
    pub(crate) fn lived(
        inserted: On<'_, '_, Insert<Lifespan>>,
        mut units: Query<'_, '_, (&mut Self, &Lifespan)>,
    ) {
        if let Ok((mut swelling, life)) = units.get_mut(inserted.entity) {
            let ends = Some(life.ends());
            swelling.set_if_neq(Self { ends, ..*swelling });
        }
    }
}

impl SimComponent for Swelling {
    const NAME: &'static str = "combat.swelling";
    type Host = UnitEntity;

    // Any start and end: a drive may cut a life before its swell starts; its decode keeps each
    // tick within the limit.
    fn check(&self, _: &World, _: Entity) -> bool {
        true
    }
}

impl Replication for Swelling {
    const KIND: DataKind = DataKind::Unit;
    type Sending = SentOnChange;
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use super::*;

    impl Swelling {
        /// It with its unit's life ending at `ends`, as a test of what reads the clock sets it.
        #[must_use]
        pub const fn ended(self, ends: Tick) -> Self {
            Self {
                ends: Some(ends),
                ..self
            }
        }
    }
}
