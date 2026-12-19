use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_common::{Tick, Ticks};
use campfire_math::{Num, Vec3};
use campfire_players::MatchEntity;
use campfire_sim::{SimComponent, StableId};
use campfire_states::{Replication, SentOnChange};
use campfire_units::UnitsWorld;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::recent_log::RecentLog;

/// The changes the mode's scripts made to every player's camera, on the match's entity, which every
/// client receives as they come and moves its own camera by, each once (03-game-scripting.md, A
/// scene moves the player's own camera). It comes with the first, so a match of none holds none.
#[derive(Component, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchCamera(RecentLog<CameraChange, 16>);

/// A change of every player's camera over `span`: each part it gives goes from where it stands on a
/// player's screen, in place of any change of that part under way, and each it gives none of goes
/// on as it did, but that a camera that goes to a place turns no further, and one that turns goes
/// no further to a place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CameraChange {
    /// Where its pivot goes, the point of the ground it looks at.
    pub place: Option<CameraPlace>,
    pub facing: Option<CameraFacing>,
    /// The height the camera's eye goes to, over the map's 0, whatever the ground under it.
    pub height: Option<Num>,
    /// The share of the slope a camera at rest looks down by that it goes to: 1 at rest, 0 level,
    /// up below 0, its eye standing as far from its pivot as at rest; above 1 steeper, its eye
    /// nearer to its pivot.
    pub tilt: Option<Num>,
    pub span: CameraSpan,
}

/// Where a camera's pivot goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CameraPlace {
    /// Nowhere: it stands where it is.
    Stand,
    Spot(CameraSpot),
}

/// What a camera goes to or turns toward: a point of the ground, or a unit, wherever it goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CameraSpot {
    Point(Vec3),
    Unit(StableId),
}

/// How a camera turns, its yaw in degrees counter-clockwise seen from above.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CameraFacing {
    /// To a yaw from looking north, the short way.
    Yaw(Num),
    /// By so many degrees.
    Turn(Num),
    /// To what it sees of a spot from the place the change gives, or from where it stands, the
    /// short way; toward a unit for `hold` past its span as well.
    Toward { spot: CameraSpot, hold: Ticks },
}

/// How long a change lasts, 0 for at once, and how much of it speeds up and slows down at its ends,
/// together at most all of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CameraSpan {
    pub lasts: Ticks,
    pub ease_in: Ticks,
    pub ease_out: Ticks,
}

impl MatchCamera {
    /// Holds `change`, given at `tick`, as the latest of the match of `world`.
    pub(crate) fn give(world: &mut World, change: CameraChange, tick: Tick) {
        let entity = world.match_entity();
        let entity = entity.expect("a match that started has its entity");
        let mut entity = world.entity_mut(entity);
        let mut camera = entity.entry::<Self>().or_default();
        camera.get_mut().0.give(change, tick);
    }

    pub const fn log(&self) -> &RecentLog<CameraChange, 16> {
        &self.0
    }
}

impl CameraChange {
    /// A camera that goes to a place, or stays over a unit, standing where it is.
    pub const STAND: Self = Self {
        place: Some(CameraPlace::Stand),
        facing: None,
        height: None,
        tilt: None,
        span: CameraSpan {
            lasts: Ticks::ZERO,
            ease_in: Ticks::ZERO,
            ease_out: Ticks::ZERO,
        },
    };

    /// Whether each place it gives lies within the world's bound, and its span's ends fit in it.
    fn is_valid(&self) -> bool {
        let Self {
            place,
            facing,
            span,
            ..
        } = self;
        let within = |spot: &CameraSpot| match spot {
            CameraSpot::Point(at) => at.within_bound(),
            CameraSpot::Unit(_) => true,
        };
        let place = match place {
            Some(CameraPlace::Spot(spot)) => within(spot),
            Some(CameraPlace::Stand) | None => true,
        };
        let facing = match facing {
            Some(CameraFacing::Toward { spot, .. }) => within(spot),
            Some(CameraFacing::Yaw(_) | CameraFacing::Turn(_)) | None => true,
        };
        place && facing && span.is_valid()
    }
}

impl CameraSpan {
    fn is_valid(self) -> bool {
        let eased = self.ease_in.get().checked_add(self.ease_out.get());
        eased.is_some_and(|eased| eased <= self.lasts.get())
    }
}

impl SimComponent for MatchCamera {
    const NAME: &'static str = "mode.camera";
    type Host = MatchEntity;

    fn check(&self, _: &World, _: Entity) -> bool {
        self.0.holds(CameraChange::is_valid)
    }
}

impl Replication for MatchCamera {
    const KIND: DataKind = DataKind::Match;
    type Sending = SentOnChange;
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use super::*;

    impl MatchCamera {
        /// Holds `change`, given at `tick`, as a test of what moves the camera gives one.
        pub fn hold(&mut self, change: CameraChange, tick: Tick) {
            self.0.give(change, tick);
        }
    }
}
