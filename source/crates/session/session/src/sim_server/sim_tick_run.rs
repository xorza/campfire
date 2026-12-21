use bevy_ecs::system::Res;
use bevy_ecs::world::World;
use campfire_net_timeline::LocalTimeline;
use campfire_runner::Session;
use campfire_runner::SessionWorld;
use campfire_sim::SimTick;
use tracing::trace_span;

use crate::sim_server::server_session::ServerSession;

/// A fixed tick of the server that runs a sim tick: whether one is due, and its run.
#[derive(Debug)]
pub(super) struct SimTickRun;

impl SimTickRun {
    /// The match's clock has reached its first tick, and its session runs on, as a replay's does to
    /// its log's end, so this fixed tick runs a sim tick; a session that ended holds no clock. A
    /// condition's parameters are checked in every phase, so one without a match reads no session.
    pub(super) fn is_due(
        timeline: Res<'_, LocalTimeline>,
        server: Res<'_, ServerSession>,
        session: Option<Res<'_, Session>>,
    ) -> bool {
        server
            .clock()
            .is_some_and(|clock| clock.sim_tick(timeline.tick()).is_some())
            && session.is_some_and(|session| session.runs_on())
    }

    /// Runs the sim tick the match's clock gives this fixed tick, the session's next: the clock is
    /// what the clients were told, so the server runs by it too.
    pub(super) fn run(world: &mut World) {
        let tick = world.resource::<LocalTimeline>().tick();
        let clock = world.resource::<ServerSession>().clock();
        let sim_tick = clock
            .and_then(|clock| clock.sim_tick(tick))
            .expect("a sim tick is due");
        assert_eq!(
            sim_tick,
            world.resource::<Session>().next_tick(),
            "the server runs every sim tick once, in order"
        );
        *world.resource_mut::<SimTick>() = SimTick::new(sim_tick);
        let _tick = trace_span!("tick", n = sim_tick.get()).entered();
        world.run_session_tick();
    }
}
