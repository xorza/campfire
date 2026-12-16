use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_common::{Tick, Ticks};
use campfire_sim::SimComponent;
use campfire_states::{Replication, SentPredicted};
use campfire_units::UnitEntity;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

/// The tick a unit of a sortie last aimed an attack, none before it first does, which its attack's
/// locomotor outlasts as Zero Hour's `m_attackLocoExpireFrame` runs on past `IS_ATTACKING`
/// (04-capabilities/navigation.md, A mover may drive by its sortie's locomotor).
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct LastAim(Option<Tick>);

impl LastAim {
    /// It aimed at `now`.
    pub(crate) const fn aimed(now: Tick) -> Self {
        Self(Some(now))
    }

    /// Whether at `now` it aimed within the last `persist`, its tick of aim included.
    pub(crate) fn within(self, now: Tick, persist: Ticks) -> bool {
        self.0
            .is_some_and(|aimed| aimed == now || now < aimed.after(persist))
    }
}

impl SimComponent for LastAim {
    const NAME: &'static str = "airfields.last_aim";
    type Host = UnitEntity;

    fn check(&self, _: &World, _: Entity) -> bool {
        true
    }
}

impl Replication for LastAim {
    const KIND: DataKind = DataKind::Unit;
    type Sending = SentPredicted;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_aim_lasts_its_persist_past_its_tick() {
        // Aimed at tick 10 with a persist of 3, it holds through tick 12 and not at 13, as Zero
        // Hour's expiry frame, now plus the persist, ends it; a persist of none holds its tick
        // alone, and a unit that never aimed holds none.
        let aimed = LastAim::aimed(Tick::new(10));
        let within = |now, persist| aimed.within(Tick::new(now), Ticks::new(persist));
        assert_eq!(
            [10, 11, 12, 13].map(|now| within(now, 3)),
            [true, true, true, false]
        );
        assert_eq!([10, 11].map(|now| within(now, 0)), [true, false]);
        assert!(!LastAim::default().within(Tick::new(10), Ticks::new(3)));
    }
}
