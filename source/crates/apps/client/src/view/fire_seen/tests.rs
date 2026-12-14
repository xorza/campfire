use bevy::ecs::system::SystemId;
use bevy::ecs::world::World;
use campfire_actions::{Cooldowns, SlotCommit, SlotKind};
use campfire_combat::{Defense, DefenseShot, Pulse, PulseAim};
use campfire_common::Ticks;
use campfire_math::{Distance, Num};
use campfire_names::Filters;
use campfire_sim::IdAllocator;
use campfire_values::Rank;

use super::*;
use crate::view::drawing::DrawingOf;

/// A world of one unit of one weapon slot, its drawing, and the systems that see its shots.
struct Sighting {
    world: World,
    unit: Entity,
    root: Entity,
    predicted: SystemId,
    received: SystemId,
}

impl Sighting {
    fn new(received: bool) -> Self {
        let mut world = World::new();
        Unpredicted::register(&mut world);
        world.init_resource::<TickRun>();
        world.init_resource::<SeenShots>();
        world.insert_resource(SimTick::new(Tick::new(10)));
        let slots = ActionSlots::new([(ActionId::new(0), SlotKind::new(0), Some(Rank::FIRST))]);
        let times = SlotTimes::ready(&slots);
        let unit = world.spawn((slots, times)).id();
        if received {
            world.entity_mut(unit).insert(Unpredicted);
        }
        let root = world.spawn(DrawingOf(unit)).id();
        let sight = FireSeen::new(world.get::<SlotTimes>(unit), None);
        world.entity_mut(root).insert(sight);
        let predicted = world.register_system(FireSeen::see_predicted);
        let received = world.register_system(FireSeen::see_received);
        Self {
            world,
            unit,
            root,
            predicted,
            received,
        }
    }

    /// Runs a tick `tick` the client runs as `run`, in which the slot is ready at `ready`, then
    /// the frame's sight of received units; the shots seen since the last.
    fn tick(&mut self, run: TickRun, tick: u64, ready: u64) -> Vec<ShotSeen> {
        self.world.insert_resource(run);
        self.world.insert_resource(SimTick::new(Tick::new(tick)));
        let mut times = self.world.get_mut::<SlotTimes>(self.unit).unwrap();
        Cooldowns::of(&mut times, None).commit(SlotCommit::cooling(
            0,
            Tick::ZERO,
            Tick::new(ready),
        ));
        self.world.run_system(self.predicted).unwrap();
        self.world.run_system(self.received).unwrap();
        std::mem::take(&mut self.world.resource_mut::<SeenShots>().seen)
    }

    /// The tick the drawing saw its slot's last shot in.
    fn fired(&self) -> Option<Tick> {
        self.world.get::<FireSeen>(self.root).unwrap().fired(0)
    }

    /// The shot of the slot's weapon at `tick`.
    const fn at(&self, tick: u64) -> ShotSeen {
        ShotSeen {
            unit: self.unit,
            from: ShotFrom::Slot(0),
            action: ActionId::new(0),
            tick: Tick::new(tick),
        }
    }
}

#[test]
fn a_predicted_shot_plays_in_its_ticks_first_prediction_alone() {
    let mut sighting = Sighting::new(false);
    let none = Vec::<ShotSeen>::new();
    // Its drawing's sight holds the slot's time from its spawn; a rise to 20 in tick 11 is a
    // shot, of tick 11, the tick its slot fired in; a slot the unit holds none of fired in none.
    assert_eq!(sighting.tick(TickRun::First, 10, 0), none);
    assert_eq!(sighting.fired(), None);
    assert_eq!(sighting.tick(TickRun::First, 11, 20), [sighting.at(11)]);
    assert_eq!(sighting.fired(), Some(Tick::new(11)));
    let sight = sighting.world.get::<FireSeen>(sighting.root).unwrap();
    assert_eq!(sight.fired(1), None);
    // A rollback restores the slot to 0 and replays the shot a tick later, ready at 21: the
    // replay holds the rise and plays nothing, nor does the next tick predicted, and the slot's
    // shot stays of the tick its effect played in.
    assert_eq!(sighting.tick(TickRun::Replay, 11, 0), none);
    assert_eq!(sighting.tick(TickRun::Replay, 12, 21), none);
    assert_eq!(sighting.tick(TickRun::First, 13, 21), none);
    assert_eq!(sighting.fired(), Some(Tick::new(11)));
    // A shot first predicted in a replay plays none; one in a tick first predicted plays.
    assert_eq!(sighting.tick(TickRun::Replay, 13, 40), none);
    assert_eq!(sighting.tick(TickRun::First, 14, 40), none);
    assert_eq!(sighting.tick(TickRun::First, 15, 50), [sighting.at(15)]);
    assert_eq!(sighting.fired(), Some(Tick::new(15)));
    // Slots that change in number start again: no shot, and none fired.
    let two = ActionSlots::new([
        (ActionId::new(0), SlotKind::new(0), Some(Rank::FIRST)),
        (ActionId::new(1), SlotKind::new(0), Some(Rank::FIRST)),
    ]);
    let times = SlotTimes::ready(&two);
    sighting
        .world
        .entity_mut(sighting.unit)
        .insert((two, times));
    assert_eq!(sighting.tick(TickRun::First, 16, 60), none);
    assert_eq!(sighting.fired(), None);
    assert_eq!(sighting.tick(TickRun::First, 17, 70), [sighting.at(17)]);
    assert_eq!(sighting.fired(), Some(Tick::new(17)));
}

#[test]
fn the_frames_fired_shots_are_those_seen_since_the_last_that_fire() {
    let [unit, gone, root, node] = [1, 2, 3, 4].map(Entity::from_raw_u32).map(Option::unwrap);
    let shot = |unit, tick| ShotSeen {
        unit,
        from: ShotFrom::Slot(0),
        action: ActionId::new(0),
        tick: Tick::new(tick),
    };
    let mut shots = SeenShots::default();
    shots
        .seen
        .extend([shot(unit, 10), shot(gone, 10), shot(unit, 11)]);
    let fire = |shot: ShotSeen| {
        (shot.unit == unit).then_some(DrawnShot {
            shot,
            root,
            at: node,
        })
    };
    shots.fire(fire);
    let fired = |tick| DrawnShot {
        shot: shot(unit, tick),
        root,
        at: node,
    };
    assert_eq!(shots.fired(), [fired(10), fired(11)]);
    // The next frame's are its own: none seen, none fired.
    shots.fire(fire);
    assert_eq!(shots.fired(), []);
}

#[test]
fn a_received_shot_plays_in_each_frame_it_rises() {
    // A unit the client only receives is seen each frame, whatever the tick's run: its rises play,
    // and the predicted sight passes it.
    let mut sighting = Sighting::new(true);
    assert!(sighting.tick(TickRun::First, 10, 0).is_empty());
    assert_eq!(sighting.tick(TickRun::Replay, 11, 20), [sighting.at(11)]);
    assert!(sighting.tick(TickRun::First, 12, 20).is_empty());
}

#[test]
fn a_defenses_shot_is_seen_as_its_last_shot_changes() {
    // A type of a pulse at its place, of action 0, then two defenses, of actions 1 and 2.
    let pulse = |action, aim| Pulse {
        action: ActionId::new(action),
        delay: Ticks::ZERO,
        swell: None,
        spread: None,
        aim,
    };
    let defense = || {
        PulseAim::Defense(Defense {
            targets: Box::new([Filters::from([])]),
            scan: Ticks::new(1),
            scan_range: Distance::new(Num::ZERO).unwrap(),
        })
    };
    let pulses = Pulses::from([
        pulse(0, PulseAim::Place),
        pulse(1, defense()),
        pulse(2, defense()),
    ]);
    let unit = Entity::from_raw_u32(1).unwrap();
    let mut ids = IdAllocator::default();
    let [first, second] = [(); 2].map(|()| ids.allocate());
    let mut shots = DefenseShots::new(2);
    let mut sight = FireSeen::new(None, Some(&shots));
    let mut seen = SeenShots::default();
    let mut see = |sight: &mut FireSeen, shots: &DefenseShots, tick| {
        sight.defend(unit, &pulses, shots, Tick::new(tick), &mut seen);
        std::mem::take(&mut seen.seen)
    };
    let at = |action, tick, target| ShotSeen {
        unit,
        action: ActionId::new(action),
        tick: Tick::new(tick),
        from: ShotFrom::Defense(target),
    };
    // No shot before the first; the second defense's shot of tick 10 is a shot of its action, at
    // its target, of the tick the client saw it in.
    assert_eq!(see(&mut sight, &shots, 10), []);
    let shot = |tick, target| DefenseShot {
        tick: Tick::new(tick),
        target,
    };
    shots.fire(1, shot(10, first));
    assert_eq!(see(&mut sight, &shots, 11), [at(2, 11, first)]);
    // Seen again unchanged, it is no shot; both shots changed are two, in the type's order.
    assert_eq!(see(&mut sight, &shots, 12), []);
    shots.fire(0, shot(12, second));
    shots.fire(1, shot(12, first));
    assert_eq!(
        see(&mut sight, &shots, 13),
        [at(1, 13, second), at(2, 13, first)]
    );
    // Defenses that change in number start again, with no shot.
    let mut three = DefenseShots::new(3);
    three.fire(2, shot(14, first));
    assert_eq!(see(&mut sight, &three, 14), []);
    assert_eq!(see(&mut sight, &three, 15), []);
}

#[test]
fn a_slot_turns_to_its_next_barrel_with_each_shot_and_back_to_the_first() {
    // Slot 1 of two barrels: 0, 1, 0; slot 0 of three, turned on its own: 0, 1, 2, 0.
    let mut turns = SlotTurns::default();
    let slot_one: Vec<usize> = (0..3).map(|_| turns.turn(1, 2)).collect();
    assert_eq!(slot_one, [0, 1, 0]);
    let slot_zero: Vec<usize> = (0..4).map(|_| turns.turn(0, 3)).collect();
    assert_eq!(slot_zero, [0, 1, 2, 0]);
    // A state of fewer barrels takes the turn within its own.
    assert_eq!(turns.turn(0, 1), 0);
}
