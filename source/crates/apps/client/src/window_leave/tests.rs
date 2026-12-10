use bevy::ecs::entity::Entity;

use super::*;

/// An app of the plugin alone, with a client that is up when `up`.
fn app(up: bool) -> App {
    let mut app = App::new();
    app.add_message::<WindowCloseRequested>();
    app.init_resource::<Time<Real>>();
    app.add_plugins(WindowLeavePlugin);
    let mut client = app.world_mut().spawn(Client);
    if !up {
        client.insert(Disconnected::default());
    }
    app
}

fn close(app: &mut App) {
    let window = Entity::PLACEHOLDER;
    app.world_mut()
        .write_message(WindowCloseRequested { window });
}

fn wait(app: &mut App, time: Duration) {
    app.world_mut()
        .resource_mut::<Time<Real>>()
        .advance_by(time);
    app.update();
}

/// A window that closes asks the client to leave, and the app stays until the server ended
/// the link, or a second passed: it ends in the frame of the close where its client was
/// down already, in the frame its link goes down, or at 1 s, and not a nanosecond before.
#[test]
fn a_closed_window_leaves_and_the_app_ends_with_its_link_or_its_wait() {
    let mut down = app(false);
    down.update();
    assert!(!down.world().contains_resource::<LeaveRequest>());
    assert_eq!(down.should_exit(), None);
    close(&mut down);
    down.update();
    assert!(down.world().contains_resource::<LeaveRequest>());
    down.update();
    assert_eq!(down.should_exit(), Some(AppExit::Success));

    let mut ended = app(true);
    close(&mut ended);
    ended.update();
    wait(&mut ended, Duration::from_millis(10));
    assert_eq!(ended.should_exit(), None);
    let mut clients = ended.world_mut().query_filtered::<Entity, With<Client>>();
    let client = clients.single(ended.world()).unwrap();
    ended
        .world_mut()
        .entity_mut(client)
        .insert(Disconnected::default());
    ended.update();
    assert_eq!(ended.should_exit(), Some(AppExit::Success));

    let mut silent = app(true);
    close(&mut silent);
    silent.update();
    wait(&mut silent, LEAVE_WAIT - Duration::from_nanos(1));
    assert_eq!(silent.should_exit(), None);
    wait(&mut silent, Duration::from_nanos(1));
    assert_eq!(silent.should_exit(), Some(AppExit::Success));
}
