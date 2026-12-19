use std::mem;

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::query::Has;
use bevy_ecs::world::World;
use campfire_common::{PlayerSlot, Tick, Ticks};
use campfire_declarations::ById;
use campfire_math::Vec3;
use campfire_sim::{
    DueIndex, EntityIndex, SimComponent, StableId, TimedKept, TimedProcess, TimedRuns,
};
use campfire_states::{Replication, SentOnChange};
use campfire_units::{Dead, UnitEntity};
use campfire_values::{TagSet, Team, UnitType};
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::enter_spec::{EnterSpec, ExitPathSpec};
use crate::fire_point::FirePoint;
use crate::riding::Riding;

/// A container's riders, in the order they entered, its owner's state
/// (04-capabilities/interaction.md, A container keeps its riders in order): each with the room it
/// takes and whether an exit waits for it; the first tick the next may leave; the exit path the
/// next leaves by, of a container of exit paths (04-capabilities/interaction.md, A rider leaves by
/// its container's exit path); and while a rider's player holds it, the player and the team it had
/// before (04-capabilities/interaction.md, A free building takes its riders' side). Every unit of
/// a container type holds one from its spawn.
#[derive(Component, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[component(on_insert = DueIndex::<Self>::pushed)]
pub struct Riders {
    riders: Vec<Rider>,
    next_exit: Tick,
    next_path: u8,
    held_from: Option<HeldFrom>,
}

/// A rider of a container: its stable id, the room it takes, whether it leaves, and the fire
/// point it holds, of a container of points.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rider {
    pub id: StableId,
    pub room: u32,
    pub leaves: bool,
    pub point: Option<FirePoint>,
}

/// The player and the team a container had before its first rider's player took it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeldFrom {
    pub owner: Option<PlayerSlot>,
    pub team: Team,
}

impl Riders {
    /// Its riders, in the order they entered.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = &Rider> {
        self.riders.iter()
    }

    pub const fn is_empty(&self) -> bool {
        self.riders.is_empty()
    }

    /// Whether `rider` rides in it.
    pub fn holds(&self, rider: StableId) -> bool {
        self.riders.iter().any(|held| held.id == rider)
    }

    /// The room its riders take, a `u64`, as the rooms a snapshot gives may sum past a `u32`.
    pub fn room(&self) -> u64 {
        self.riders.iter().map(|rider| u64::from(rider.room)).sum()
    }

    /// The room its riders hold against the capacity of `spec`, its container's entry: none for a
    /// container of changes, which takes a rider in place of the one inside
    /// (04-capabilities/interaction.md, A rider may change its container), its player's network's
    /// for a network's, as `network` gives it, none for a container no player holds
    /// (04-capabilities/interaction.md, A container may share its riders with its player's
    /// others), and its own riders' for any other.
    pub(crate) fn held(&self, spec: &EnterSpec, network: impl FnOnce() -> Option<u64>) -> u64 {
        if !spec.changes.is_empty() {
            return 0;
        }
        (spec.network.then(network).flatten()).unwrap_or_else(|| self.room())
    }

    /// The player and the team it had before a rider's player took it, while one holds it.
    pub const fn held_from(&self) -> Option<HeldFrom> {
        self.held_from
    }

    /// Takes in `rider`, after the others, at the first of `points` fire points no rider holds,
    /// if one is free.
    pub(crate) fn take(&mut self, rider: StableId, room: u32, points: usize) {
        debug_assert!(!self.holds(rider), "a rider rides in one container once");
        let point = (0..points)
            .filter_map(FirePoint::new)
            .find(|&at| self.held_by(at).is_none());
        self.riders.push(Rider {
            id: rider,
            room,
            leaves: false,
            point,
        });
    }

    /// The rider that holds the fire point `at`, if one does.
    fn held_by(&self, at: FirePoint) -> Option<StableId> {
        let held = self.riders.iter().find(|rider| rider.point == Some(at));
        held.map(|rider| rider.id)
    }

    /// Moves `rider` to the free fire point of `points` nearest `target`, when it is nearer than
    /// its own, as Zero Hour's `GarrisonContain::trackTargets` moves a rider to its victim's
    /// nearest point; whether it moved.
    pub(crate) fn aim(&mut self, rider: StableId, points: &[Vec3], target: Vec3) -> bool {
        let distance = |at: FirePoint| {
            let offset = points[at.index()].ground_offset(target);
            offset.length_squared_bits()
        };
        let Some(at) = self.riders.iter().position(|held| held.id == rider) else {
            return false;
        };
        let own = self.riders[at].point;
        let nearest = (0..points.len())
            .filter_map(FirePoint::new)
            .filter(|&point| Some(point) == own || self.held_by(point).is_none())
            .min_by_key(|&point| (distance(point), point));
        if nearest == own {
            return false;
        }
        self.riders[at].point = nearest;
        true
    }

    /// Notes that a rider's player took it from `from`.
    pub(crate) const fn hold_from(&mut self, from: HeldFrom) {
        self.held_from = Some(from);
    }

    /// Gives back what a rider's player took of it, once its last rider left.
    pub(crate) const fn give_back(&mut self) -> Option<HeldFrom> {
        self.held_from.take()
    }

    /// Lets `rider` out after the riders that leave before it; whether it rides in it.
    pub(crate) fn let_out(&mut self, rider: StableId) -> bool {
        let held = self.riders.iter_mut().find(|held| held.id == rider);
        held.map(|held| held.leaves = true).is_some()
    }

    /// Lets out each rider `leaves` selects, in their order, after the riders that leave before
    /// it; whether it selected any.
    pub(crate) fn let_out_each(&mut self, mut leaves: impl FnMut(StableId) -> bool) -> bool {
        let mut any = false;
        for rider in &mut self.riders {
            if leaves(rider.id) {
                rider.leaves = true;
                any = true;
            }
        }
        any
    }

    /// Lets every rider out, in their order.
    pub(crate) fn evacuate(&mut self) {
        for rider in &mut self.riders {
            rider.leaves = true;
        }
    }

    /// The first rider that leaves, out of it, when one does and its time came at `now`; the
    /// next leaves `exit` after.
    pub(crate) fn leave(&mut self, now: Tick, exit: Ticks) -> Option<StableId> {
        if now < self.next_exit {
            return None;
        }
        let at = self.riders.iter().position(|rider| rider.leaves)?;
        self.next_exit = now.after(exit);
        Some(self.riders.remove(at).id)
    }

    /// Takes `rider` out of it, as the rider leaves the match; whether it rode in it.
    pub(crate) fn drop_rider(&mut self, rider: StableId) -> bool {
        let at = self.riders.iter().position(|held| held.id == rider);
        at.map(|at| self.riders.remove(at)).is_some()
    }

    /// Every rider, out of it, in their order, as it falls or leaves the match.
    pub(crate) fn empty(&mut self) -> Vec<Rider> {
        mem::take(&mut self.riders)
    }

    /// Whether a rider waits to leave it, for which a flier lands.
    pub(crate) fn any_leaves(&self) -> bool {
        self.riders.iter().any(|rider| rider.leaves)
    }

    /// The tick its next rider leaves, while one waits to.
    pub(crate) fn exit_due(&self) -> Option<Tick> {
        self.any_leaves().then_some(self.next_exit)
    }

    /// The place, among its container's exit paths `paths`, of the one the next rider leaves by: the
    /// first open to it, of `tags`, from the turn's on, as Zero Hour's `OpenContain` cycles
    /// `ExitStart01` on; none where none is open.
    pub(crate) fn next_path(&self, paths: &[ExitPathSpec], tags: TagSet) -> Option<usize> {
        let turn = usize::from(self.next_path);
        (0..paths.len())
            .map(|past| (turn + past) % paths.len())
            .find(|&at| paths[at].opens(tags))
    }

    /// Turns to the path after the one at `at`, which a rider left by, of `count`.
    pub(crate) fn took_path(&mut self, at: usize, count: usize) {
        debug_assert!(at < count, "a rider leaves by a path of its container");
        self.next_path = u8::try_from((at + 1) % count).expect("at most 256 exit paths");
    }
}

/// A living container is due as its next rider may leave, while one waits to; a dead one lets every
/// rider out as it falls (04-capabilities/interaction.md, A rider leaves at a free cell by the
/// container).
impl TimedProcess for Riders {
    const RUNS: TimedRuns = TimedRuns::Server;
    const KEPT: TimedKept = TimedKept::BySetters;
    type Parts = (&'static Self, Has<Dead>);
    type Books = ();

    fn due((): &(), (riders, dead): (&Self, bool)) -> Option<Tick> {
        riders.exit_due().filter(|_| !dead)
    }
}

impl SimComponent for Riders {
    const NAME: &'static str = "interaction.riders";
    type Host = UnitEntity;

    // A container of its type, whose riders each ride in it, once, each at a point of its type
    // that no other holds, and fit its room; one a rider's player took holds a rider.
    fn check(&self, world: &World, entity: Entity) -> bool {
        let Some(spec) = world
            .get::<UnitType>(entity)
            .and_then(|&unit_type| world.resource::<ById<UnitType, EnterSpec>>().get(unit_type))
        else {
            return false;
        };
        let Some(&container) = world.get::<StableId>(entity) else {
            return false;
        };
        let index = world.resource::<EntityIndex>();
        let ride = self.riders.iter().all(|rider| {
            let riding = index.get(rider.id).and_then(|at| world.get::<Riding>(at));
            riding.is_some_and(|riding| riding.container() == container)
        });
        let before = |at: usize| self.riders[..at].iter();
        let once = (self.riders.iter().enumerate())
            .all(|(at, rider)| before(at).all(|held| held.id != rider.id));
        let points = spec.fire.points().len();
        let pointed = self.riders.iter().enumerate().all(|(at, rider)| {
            rider.point.is_none_or(|point| {
                point.index() < points && before(at).all(|held| held.point != Some(point))
            })
        });
        let fit = self.room() <= u64::from(spec.capacity);
        let held = self.held_from.is_none() || !self.riders.is_empty();
        let path = usize::from(self.next_path) < spec.exit_paths.len().max(1);
        ride && once && pointed && fit && held && path
    }
}

impl Replication for Riders {
    const KIND: DataKind = DataKind::Riders;
    type Sending = SentOnChange;
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use crate::riders::{HeldFrom, Rider, Riders};

    impl Riders {
        /// A container's part of `riders`, in their order, and of `held_from`, with no rule of
        /// its own held: what a test of a restore's checks decodes.
        pub fn unchecked(
            riders: impl IntoIterator<Item = Rider>,
            held_from: Option<HeldFrom>,
        ) -> Self {
            Self {
                riders: riders.into_iter().collect(),
                held_from,
                ..Self::default()
            }
        }
    }
}
