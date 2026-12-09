use core::time::Duration;

use super::*;

#[derive(Debug, Resource, Default)]
struct SendCount(usize);

fn count_sends(mut count: ResMut<'_, SendCount>) {
    count.0 += 1;
}

fn add_replication_tick_test_systems(app: &mut App) {
    app.add_systems(
        RunFixedMainLoop,
        ServerSendPlugin::update_replication_tick
            .in_set(RunFixedMainLoopSystems::AfterFixedMainLoop),
    );
    app.add_systems(
        PostUpdate,
        count_sends.run_if(resource_changed::<ServerTick>),
    );
}

fn clear_send_state(app: &mut App) {
    app.world_mut().run_schedule(PostUpdate);
    app.world_mut().resource_mut::<SendCount>().0 = 0;
    app.world_mut().clear_trackers();
}

#[test]
fn an_unchanged_timeline_sends_nothing() {
    let mut app = App::new();
    app.init_resource::<Time>();
    app.insert_resource(LocalTimeline::default());
    app.insert_resource(ReplicationTimer::default());
    app.init_resource::<ServerTick>();
    app.init_resource::<SendCount>();
    add_replication_tick_test_systems(&mut app);
    clear_send_state(&mut app);

    app.world_mut()
        .resource_mut::<Time>()
        .advance_by(Duration::from_millis(1));
    app.world_mut().run_schedule(RunFixedMainLoop);
    app.world_mut().run_schedule(PostUpdate);

    assert_eq!(app.world().resource::<ServerTick>().get(), 0);
    assert_eq!(app.world().resource::<SendCount>().0, 0);
}

#[test]
fn several_fixed_ticks_make_one_replication_tick_after_the_fixed_loop() {
    let mut app = App::new();
    app.init_resource::<Time>();
    app.insert_resource(LocalTimeline::default());
    app.insert_resource(ReplicationTimer::default());
    app.init_resource::<ServerTick>();
    app.init_resource::<SendCount>();
    add_replication_tick_test_systems(&mut app);
    clear_send_state(&mut app);

    app.world_mut().resource_mut::<LocalTimeline>().shift(2);
    app.world_mut()
        .resource_mut::<Time>()
        .advance_by(Duration::from_millis(1));
    app.world_mut().run_schedule(RunFixedMainLoop);
    app.world_mut().run_schedule(PostUpdate);

    assert_eq!(app.world().resource::<ServerTick>().get(), 1);
    assert_eq!(app.world().resource::<SendCount>().0, 1);
}

#[test]
fn a_paused_app_sends_at_the_interval_of_real_time_with_no_fixed_step() {
    // Paused, the virtual clock stands still and no fixed step runs: the 10 ms interval
    // passes on real time, and its send goes at the timeline's tick, once each interval.
    let mut app = App::new();
    app.init_resource::<Time>();
    app.init_resource::<Time<Real>>();
    app.init_resource::<Time<Virtual>>();
    app.world_mut().resource_mut::<Time<Virtual>>().pause();
    // Real time's first update gives no delta, only its start.
    app.world_mut()
        .resource_mut::<Time<Real>>()
        .update_with_duration(Duration::ZERO);
    app.insert_resource(LocalTimeline::default());
    app.insert_resource(ReplicationTimer::new(Duration::from_millis(10)));
    app.init_resource::<ServerTick>();
    app.init_resource::<SendCount>();
    add_replication_tick_test_systems(&mut app);
    clear_send_state(&mut app);
    let frame = |app: &mut App, real_ms| {
        app.world_mut().clear_trackers();
        app.world_mut()
            .resource_mut::<Time<Real>>()
            .update_with_duration(Duration::from_millis(real_ms));
        app.world_mut().run_schedule(RunFixedMainLoop);
        app.world_mut().run_schedule(PostUpdate);
    };
    frame(&mut app, 4);
    assert_eq!(app.world().resource::<ServerTick>().get(), 0);
    frame(&mut app, 6);
    assert_eq!(app.world().resource::<ServerTick>().get(), 1);
    frame(&mut app, 4);
    assert_eq!(app.world().resource::<ServerTick>().get(), 1);
    frame(&mut app, 6);
    assert_eq!(app.world().resource::<ServerTick>().get(), 2);
    assert_eq!(app.world().resource::<SendCount>().0, 2);
}

#[test]
fn elapsed_interval_on_no_fixed_frame_sends_on_next_fixed_frame() {
    let mut app = App::new();
    app.init_resource::<Time>();
    app.insert_resource(LocalTimeline::default());
    app.insert_resource(ReplicationTimer::new(Duration::from_millis(10)));
    app.init_resource::<ServerTick>();
    app.init_resource::<SendCount>();
    add_replication_tick_test_systems(&mut app);
    clear_send_state(&mut app);

    app.world_mut()
        .resource_mut::<Time>()
        .advance_by(Duration::from_millis(10));
    app.world_mut().run_schedule(RunFixedMainLoop);
    app.world_mut().run_schedule(PostUpdate);

    assert_eq!(app.world().resource::<ServerTick>().get(), 0);
    assert_eq!(app.world().resource::<SendCount>().0, 0);

    app.world_mut().clear_trackers();
    app.world_mut().resource_mut::<LocalTimeline>().shift(1);
    app.world_mut()
        .resource_mut::<Time>()
        .advance_by(Duration::from_millis(1));
    app.world_mut().run_schedule(RunFixedMainLoop);
    app.world_mut().run_schedule(PostUpdate);

    assert_eq!(app.world().resource::<ServerTick>().get(), 1);
    assert_eq!(app.world().resource::<SendCount>().0, 1);
}
