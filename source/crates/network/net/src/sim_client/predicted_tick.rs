use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::lifecycle::{Add, Remove};
use bevy_ecs::observer::On;
use bevy_ecs::query::With;
use bevy_ecs::system::{Commands, Query, Res, ResMut};
use bevy_ecs::world::{Mut, World};
use bevy_replicon::prelude::Remote;
use bevy_time::{Fixed, Time, Virtual};
use campfire_host::{JoinState, SentInputs, TickRun};
use campfire_net_replication::Predicted;
use campfire_net_timeline::{LocalTimeline, Rollback};
use campfire_sim::{
    MatchRate, PredictionStarted, SimTick, SimUpdate, StateRewritten, TickInput, TickInputs,
    Unpredicted,
};
use campfire_units::UnitsWorld;

use crate::local_pace::frame_most;

/// The tick a client predicts in a fixed tick, and its world's marks of what it predicts.
#[derive(Debug)]
pub(super) struct PredictedTick;

impl PredictedTick {
    /// Bounds the client's frames as its server's are, to `frame_most` of the match's rate,
    /// which a local match's pace then follows.
    pub(super) fn bound_frames(rate: Res<'_, MatchRate>, mut time: ResMut<'_, Time<Virtual>>) {
        time.set_max_delta(frame_most(rate.rate()));
    }

    /// Whether the fixed tick that runs is its frame's last: the frame's time left is under a tick,
    /// as Bevy's loop takes each tick's time before it runs the tick.
    pub(super) fn is_last_of_frame(time: Res<'_, Time<Fixed>>) -> bool {
        time.overstep() < time.timestep()
    }

    /// Runs the sim tick of the current network tick with the player's inputs stamped for it; in a
    /// rollback, the network stack has wound its timeline back, so the sim follows. The match's state,
    /// which every tick reads, reaches the client on the match's entity: until it holds it, the client
    /// predicts nothing, as it holds no unit either.
    pub(super) fn run(world: &mut World) {
        let tick = world.resource::<LocalTimeline>().tick();
        let Some(playing) = world.resource::<JoinState>().playing() else {
            return;
        };
        if world.match_entity().is_none() {
            return;
        }
        let player_slot = playing.chain.player_slot();
        let Some(sim_tick) = playing.clock.sim_tick(tick) else {
            return;
        };
        *world.resource_mut::<SimTick>() = SimTick::new(sim_tick);
        let run = if world.contains_resource::<Rollback>() {
            TickRun::Replay
        } else {
            TickRun::First
        };
        world.resource_mut::<TickRun>().set_if_neq(run);
        world.resource_scope(|world, sent: Mut<'_, SentInputs>| {
            let mut inputs = world.resource_mut::<TickInputs>();
            for payload in sent.at(sim_tick) {
                inputs.push(TickInput {
                    player_slot,
                    payload,
                });
            }
        });
        world.run_schedule(SimUpdate);
    }

    /// Tells the sim, once the stack restored the parts it predicts and before it runs the ticks
    /// again, that its state was written from outside it, so each cache that follows the state's
    /// changes builds again from the restored state (04-capabilities/00-overview.md, One due index for
    /// each timed process).
    pub(super) fn rewrite_after_rollback(world: &mut World) {
        world.trigger(StateRewritten);
    }

    /// Marks each replicated entity `Unpredicted` while it is not predicted, in whatever order the
    /// two markers arrive, and again as the server stops its prediction here, as its owner changes.
    /// The client tells the sim of each unit it starts to predict, as it comes predicted or as its
    /// prediction begins, after the batch that brought it, so the sim's caches take its parts.
    pub(super) fn mark_unpredicted(world: &mut World) {
        world.add_observer(
            |added: On<'_, '_, Add<Remote>>,
             predicted: Query<'_, '_, (), With<Predicted>>,
             mut commands: Commands<'_, '_>| {
                if !predicted.contains(added.entity) {
                    commands.entity(added.entity).insert(Unpredicted);
                }
            },
        );
        world.add_observer(
            |added: On<'_, '_, Add<Predicted>>, mut commands: Commands<'_, '_>| {
                commands.entity(added.entity).remove::<Unpredicted>();
                commands.trigger(PredictionStarted {
                    entity: added.entity,
                });
            },
        );
        world.add_observer(
            |removed: On<'_, '_, Remove<Predicted>>,
             replicated: Query<'_, '_, (), With<Remote>>,
             mut commands: Commands<'_, '_>| {
                if replicated.contains(removed.entity) {
                    commands.entity(removed.entity).try_insert(Unpredicted);
                }
            },
        );
    }
}
