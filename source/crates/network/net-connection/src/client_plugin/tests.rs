use campfire_net_core::PeerId;

use super::*;
use crate::connection_state::DisconnectedReason;
use crate::remote_id::RemoteId;

#[derive(Debug, Resource, Default)]
struct Started(Vec<Entity>);

/// A client starts disconnected unless it spawns in another state, and its connect starts its
/// link.
#[test]
fn a_client_starts_disconnected_unless_it_spawns_connected_and_a_connect_starts_its_link() {
    let mut app = App::new();
    app.add_plugins(ClientPlugin);
    app.init_resource::<Started>();
    app.add_observer(
        |start: On<'_, '_, LinkStart>, mut started: ResMut<'_, Started>| {
            started.0.push(start.entity);
        },
    );
    let fresh = app.world_mut().spawn(Client).id();
    let connected = app
        .world_mut()
        .spawn((Client, RemoteId(PeerId::Entity(0)), Connected))
        .id();
    app.world_mut().flush();

    assert_eq!(
        app.world()
            .get::<Disconnected>(fresh)
            .map(|disconnected| disconnected.reason),
        Some(DisconnectedReason::Initial)
    );
    let held = app.world().entity(connected);
    assert!(held.contains::<Connected>());
    assert!(!held.contains::<Disconnected>());

    app.world_mut().trigger(Connect::from(fresh));
    app.world_mut().flush();
    assert_eq!(app.world().resource::<Started>().0, [fresh]);
}
