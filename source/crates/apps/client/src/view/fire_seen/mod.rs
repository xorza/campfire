use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::event::Event;
use bevy::ecs::query::{Allow, Changed, With};
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::SystemSet;
use bevy::ecs::system::{If, Query, Res, ResMut, SystemParam};
use campfire_actions::{ActionSlots, SlotTimes};
use campfire_combat::{DefenseShots, Pulses};
use campfire_common::Tick;
use campfire_declarations::ById;
use campfire_host::TickRun;
use campfire_sim::{SimTick, StableId, Unpredicted};
use campfire_values::{ActionId, UnitType};

use crate::view::drawing::Drawing;

/// The systems that see the frame's shots, which each system that reads a drawing's sight
/// follows.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct SightSystems;

/// A shot the client saw a unit fire: the unit, its action, the sim's tick after the tick it
/// fired in, and what fired it.
#[derive(Event, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ShotSeen {
    pub(crate) unit: Entity,
    pub(crate) action: ActionId,
    pub(crate) tick: Tick,
    pub(crate) from: ShotFrom,
}

/// What fired a shot: a slot of its unit's, by its place among its slots, which aims at what its
/// unit's attack aims at; or a defense of its type's, at the unit it struck
/// (projectiles-that-can-be-shot.md, A type may defend with a weapon of its own).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ShotFrom {
    Slot(usize),
    Defense(StableId),
}

/// The shots the client saw since its drawings last fired them, in the order it saw them, and
/// the frame's shots as their drawings fired them, which the effects play.
#[derive(Resource, Debug, Default)]
pub(crate) struct SeenShots {
    seen: Vec<ShotSeen>,
    fired: Vec<DrawnShot>,
}

/// A shot as its drawing fired it: its drawing's root, and where its fire plays, the node of the
/// bone of the barrel its slot turned to, or its root for a barrel of none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DrawnShot {
    pub(crate) shot: ShotSeen,
    pub(crate) root: Entity,
    pub(crate) at: Entity,
}

/// On the root of the drawing of a unit of slots or defenses, from its spawn: the latest tick the
/// client saw each slot of its unit ready at, a rise past which is a shot, and the tick it saw
/// each slot's last shot in, the one tick its effect and its look's phase name (02-engine-core.md,
/// The client derives an attack's phase), a rollback that sets a slot back and fires it again
/// playing no second shot; the tick each defense of its unit fired its last shot the client saw
/// in, another tick a shot (projectiles-that-can-be-shot.md, A beam is a look of its shot); the
/// barrel of its look each weapon slot of its look fires its next shot from
/// (02-engine-core.md, A shot's effect at its barrel); and the barrel of its type each of its
/// unit's slots launches its next projectile from (02-engine-core.md, A predicted shot draws a
/// stand-in).
#[derive(Component, Debug, Default)]
pub(crate) struct FireSeen {
    ready: Vec<Tick>,
    fired: Vec<Option<Tick>>,
    defended: Vec<Option<Tick>>,
    pub(crate) turns: SlotTurns,
    pub(crate) launches: SlotTurns,
}

/// The barrel each slot fires its next shot from, by the slot's place, as Zero Hour turns a
/// weapon's barrel with each shot.
#[derive(Debug, Default)]
pub(crate) struct SlotTurns(Vec<usize>);

/// What a sight of a unit's slots' times does with a rise: plays it as a shot at the tick, or holds
/// the ready ticks alone, in a tick a rollback replays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sight {
    Plays(Tick),
    Holds,
}

/// What a sight of shots writes: the roots' sights and the shots seen.
#[derive(SystemParam)]
pub(crate) struct Sights<'w, 's> {
    seen: Query<'w, 's, &'static mut FireSeen>,
    shots: ResMut<'w, SeenShots>,
}

/// A unit as its slots' times are seen: the unit, its times and its slots.
#[derive(Debug, Clone, Copy)]
struct TimedUnit<'a> {
    unit: Entity,
    times: &'a SlotTimes,
    slots: &'a ActionSlots,
}

/// A unit whose slots' times changed: the unit, its times, its slots and its drawing.
type Timed = (
    Entity,
    &'static SlotTimes,
    &'static ActionSlots,
    &'static Drawing,
);

/// The units the client predicts whose slots' times changed in the tick.
type Predicted<'w, 's> = Query<'w, 's, Timed, Changed<SlotTimes>>;

/// The units the client only receives whose slots' times changed in the frame.
type Received<'w, 's> =
    Query<'w, 's, Timed, (Changed<SlotTimes>, With<Unpredicted>, Allow<Unpredicted>)>;

/// The units whose defenses' last shots changed in the frame, each with its type and its drawing:
/// the server's alone, which no client predicts.
type Defended<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static UnitType,
        &'static DefenseShots,
        &'static Drawing,
    ),
    (Changed<DefenseShots>, Allow<Unpredicted>),
>;

impl FireSeen {
    /// Sees the shots of the units the client predicts, in each tick it runs: a rise of a slot's
    /// ready tick is a shot in a tick the client predicts the first time, and a tick a rollback
    /// replays updates the ready ticks it holds alone, so a shot the replay moves to a later tick
    /// plays once (02-engine-core.md, A shot plays in its tick's first prediction).
    pub(crate) fn see_predicted(
        (run, tick): (Res<'_, TickRun>, Res<'_, SimTick>),
        units: Predicted<'_, '_>,
        mut sights: Sights<'_, '_>,
    ) {
        let sight = match *run {
            TickRun::First => Sight::Plays(tick.start()),
            TickRun::Replay => Sight::Holds,
        };
        sights.see(units.iter(), sight);
    }

    /// Sees the shots of the units the client only receives, each frame, which no rollback
    /// replays.
    pub(crate) fn see_received(
        tick: Res<'_, SimTick>,
        units: Received<'_, '_>,
        mut sights: Sights<'_, '_>,
    ) {
        sights.see(units.iter(), Sight::Plays(tick.start()));
    }

    /// Sees the shots of each unit's defenses, each frame, as each last shot changes: a shot of
    /// the defense's action at the unit it struck; in a match of combat, whose book of pulses it
    /// reads. A unit whose drawing holds no sight fires none.
    pub(crate) fn see_defenses(
        (tick, If(pulses)): (Res<'_, SimTick>, If<Res<'_, ById<UnitType, Pulses>>>),
        units: Defended<'_, '_>,
        mut sights: Sights<'_, '_>,
    ) {
        for (unit, &unit_type, shots, drawing) in &units {
            let Ok(mut seen) = sights.seen.get_mut(drawing.root()) else {
                continue;
            };
            let pulses = pulses
                .get(unit_type)
                .expect("a unit of defense shots is of a type of defenses");
            seen.defend(unit, pulses, shots, tick.start(), &mut sights.shots);
        }
    }

    /// The sight of a drawing as it is spawned, of a unit of slots at `times` and of defenses'
    /// last shots `shots`, each none for a unit of none, which holds no shot.
    pub(crate) fn new(times: Option<&SlotTimes>, shots: Option<&DefenseShots>) -> Self {
        let ready: Vec<Tick> = times
            .into_iter()
            .flat_map(SlotTimes::iter)
            .map(|time| time.ready_at)
            .collect();
        let defended = shots.into_iter().flat_map(DefenseShots::iter);
        Self {
            fired: vec![None; ready.len()],
            ready,
            defended: defended.map(|shot| shot.map(|shot| shot.tick)).collect(),
            ..Self::default()
        }
    }

    /// Takes `shots`, the last shots of the defenses `pulses` gives `unit`'s type: each whose
    /// tick is other than the one it holds is a shot it adds to `seen`, of `tick`, none when its
    /// defenses changed in number, which start again with no shot; then it holds each.
    fn defend(
        &mut self,
        unit: Entity,
        pulses: &Pulses,
        shots: &DefenseShots,
        tick: Tick,
        seen: &mut SeenShots,
    ) {
        if self.defended.len() == shots.iter().len() {
            let held = self.defended.iter().zip(shots.iter());
            for ((&held, shot), pulse) in held.zip(pulses.defenses()) {
                if let Some(shot) = shot.filter(|shot| held != Some(shot.tick)) {
                    seen.seen.push(ShotSeen {
                        unit,
                        action: pulse.action,
                        tick,
                        from: ShotFrom::Defense(shot.target),
                    });
                }
            }
        }
        self.defended.clear();
        self.defended
            .extend(shots.iter().map(|shot| shot.map(|shot| shot.tick)));
    }

    /// The tick the client saw `slot` fire its last shot in; none before its first, and for a
    /// slot its unit holds none of.
    pub(crate) fn fired(&self, slot: u8) -> Option<Tick> {
        self.fired.get(usize::from(slot)).copied().flatten()
    }

    /// Takes the slots' times of `timed`: each slot whose ready tick rose past the one it holds
    /// fired, a shot it adds to `shots` and holds the tick of as `sight` plays it, none when its
    /// slots changed in number, which start again with no shot; then it holds the latest of each.
    fn see(&mut self, timed: TimedUnit<'_>, sight: Sight, shots: &mut SeenShots) {
        let TimedUnit { unit, times, slots } = timed;
        let fresh = self.ready.len() != times.iter().len();
        if let (Sight::Plays(tick), false) = (sight, fresh) {
            for (at, (time, slot)) in times.iter().zip(slots.iter()).enumerate() {
                let rose = self.ready.get(at).is_some_and(|held| time.ready_at > *held);
                if let Some(action) = slot.action.filter(|_| rose) {
                    self.fired[at] = Some(tick);
                    shots.seen.push(ShotSeen {
                        unit,
                        action,
                        tick,
                        from: ShotFrom::Slot(at),
                    });
                }
            }
        }
        if fresh {
            self.ready.clear();
            self.ready.extend(times.iter().map(|time| time.ready_at));
            self.fired.clear();
            self.fired.resize(self.ready.len(), None);
        } else {
            for (held, time) in self.ready.iter_mut().zip(times.iter()) {
                *held = (*held).max(time.ready_at);
            }
        }
    }
}

impl Sights<'_, '_> {
    /// Sees each of `units` as `sight` takes its shots; a unit whose drawing holds no sight,
    /// spawned for a unit of no slots, fires none.
    fn see<'a>(
        &mut self,
        units: impl Iterator<Item = (Entity, &'a SlotTimes, &'a ActionSlots, &'a Drawing)>,
        sight: Sight,
    ) {
        for (unit, times, slots, drawing) in units {
            if let Ok(mut fired) = self.seen.get_mut(drawing.root()) {
                let timed = TimedUnit { unit, times, slots };
                fired.see(timed, sight, &mut self.shots);
            }
        }
    }
}

impl SeenShots {
    /// Fires each shot seen since the last frame's, in the order the client saw them: the
    /// frame's fired shots become each one `fire` gives, none for a shot whose unit or drawing
    /// is gone.
    pub(crate) fn fire(&mut self, mut fire: impl FnMut(ShotSeen) -> Option<DrawnShot>) {
        self.fired.clear();
        let seen = self.seen.drain(..);
        self.fired.extend(seen.filter_map(&mut fire));
    }

    /// The frame's shots as their drawings fired them.
    pub(crate) fn fired(&self) -> &[DrawnShot] {
        &self.fired
    }
}

impl SlotTurns {
    /// The barrel of `barrels` the slot `slot` fires from, and turns it to the next, back to the
    /// first after the last.
    pub(crate) fn turn(&mut self, slot: usize, barrels: usize) -> usize {
        if self.0.len() <= slot {
            self.0.resize(slot + 1, 0);
        }
        let barrel = self.0[slot] % barrels;
        self.0[slot] = (barrel + 1) % barrels;
        barrel
    }
}

#[cfg(test)]
pub(crate) mod reach_in {
    use super::*;

    impl FireSeen {
        /// The sight of a drawing whose slots fired their last shots in the ticks `fired`.
        pub(crate) fn firing(fired: impl IntoIterator<Item = Option<Tick>>) -> Self {
            let fired: Vec<_> = fired.into_iter().collect();
            Self {
                ready: vec![Tick::default(); fired.len()],
                fired,
                ..Self::default()
            }
        }
    }
}

#[cfg(test)]
mod tests;
