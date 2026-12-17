use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_math::Num;
use campfire_sim::SimComponent;
use campfire_states::{Replication, SentPredicted};
use campfire_units::{MoveStep, UnitEntity};
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

/// The way a Zero Hour mover turned its last tick: straight, or left or right as far as its turn
/// lets it, short of the way it wanted, as `PhysicsBehavior` keeps its turning for its draw
/// (04-capabilities/navigation.md, A mover's turning is a part).
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Turning {
    #[default]
    Straight,
    Left,
    Right,
}

impl Turning {
    /// The turning of a mover that wanted to turn `turn` degrees, left positive, and turned at
    /// most `most`, as `rotateObjAroundLocoPivot` tells it: its way when the turn passes the most,
    /// straight within it and for none, a turn that twitches.
    pub(crate) fn of(turn: Option<Num>, most: Num) -> Self {
        match turn {
            Some(turn) if turn > most => Self::Left,
            Some(turn) if turn < -most => Self::Right,
            _ => Self::Straight,
        }
    }
}

impl SimComponent for Turning {
    const NAME: &'static str = "navigation.turning";
    type Host = UnitEntity;

    // A unit that walks turns.
    fn check(&self, world: &World, entity: Entity) -> bool {
        world.get::<MoveStep>(entity).is_some()
    }
}

impl Replication for Turning {
    const KIND: DataKind = DataKind::Unit;
    type Sending = SentPredicted;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turn_past_the_most_turns_its_way_and_one_within_it_goes_straight() {
        // At most 6° a tick: a wanted 7° turns left and −7° right; 6°, −6° and 0° turn within it,
        // straight; and a turn that twitches is none.
        let most = Num::int(6);
        let of = |turn: i64| Turning::of(Some(Num::int(turn)), most);
        assert_eq!(of(7), Turning::Left);
        assert_eq!(of(-7), Turning::Right);
        assert_eq!([of(6), of(-6), of(0)], [Turning::Straight; 3]);
        assert_eq!(Turning::of(None, most), Turning::Straight);
    }
}
