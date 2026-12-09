use campfire_net_link::{LinkPlugin, Server};
use campfire_net_payload::AppCode;

use super::*;

/// The reasons each `Unlink` of the app gave, in order.
#[derive(Debug, Resource, Default)]
struct Unlinks(Vec<(Entity, UnlinkReason)>);

fn app() -> App {
    let mut app = App::new();
    app.add_plugins((LinkPlugin, ConnectionPlugin));
    app.init_resource::<Unlinks>();
    app.add_observer(
        |unlink: On<'_, '_, Unlink>, mut unlinks: ResMut<'_, Unlinks>| {
            unlinks.0.push((unlink.entity, unlink.reason));
        },
    );
    app
}

/// A side of a connection, which the lifecycle treats alike.
#[derive(Debug, Clone, Copy)]
enum Side {
    Client,
    LinkOf,
}

const SIDES: [Side; 2] = [Side::Client, Side::LinkOf];

impl Side {
    /// Spawns a connection of the side with no state yet: a client with its link's address, or a
    /// link of a new server.
    fn spawn(self, app: &mut App) -> Entity {
        match self {
            Self::Client => app
                .world_mut()
                .spawn((Client, LocalAddress("127.0.0.1:10001".parse().unwrap())))
                .id(),
            Self::LinkOf => {
                let server = app.world_mut().spawn(Server).id();
                app.world_mut().spawn(LinkOf { server }).id()
            }
        }
    }
}

fn disconnected(app: &App, entity: Entity) -> Option<DisconnectedReason> {
    app.world()
        .get::<Disconnected>(entity)
        .map(|disconnected| disconnected.reason)
}

/// Each state of a link is its connection's, on either side: linking is connecting, linked
/// connected, and unlinked disconnected, and a connection holds one of them. A client names itself by its link's address and its
/// peer as the server; a server's link names itself as the server and its peer by its entity.
#[test]
fn a_connection_takes_each_state_of_its_link() {
    for side in SIDES {
        let mut app = app();
        let entity = side.spawn(&mut app);
        let states = |app: &App| {
            let entity = app.world().entity(entity);
            [
                entity.contains::<Connecting>(),
                entity.contains::<Connected>(),
                entity.contains::<Disconnected>(),
            ]
        };
        assert_eq!(states(&app), [false, false, false], "{side:?}");

        app.world_mut().entity_mut(entity).insert(Linking);
        app.world_mut().flush();
        assert_eq!(states(&app), [true, false, false], "{side:?}");

        app.world_mut().entity_mut(entity).insert(Linked);
        app.world_mut().flush();
        assert_eq!(states(&app), [false, true, false], "{side:?}");
        let held = app.world().entity(entity);
        let ids = (
            held.get::<LocalId>().unwrap().0,
            held.get::<RemoteId>().unwrap().0,
        );
        match side {
            Side::Client => {
                let local = PeerId::Address("127.0.0.1:10001".parse().unwrap());
                assert_eq!(ids, (local, PeerId::Server));
                assert!(!held.contains::<ClientOf>());
            }
            Side::LinkOf => {
                assert_eq!(ids, (PeerId::Server, PeerId::Entity(entity.to_bits())));
                assert!(held.contains::<ClientOf>());
            }
        }
        let peer_map = &app.world().resource::<NetworkingState>().peer_map;
        assert_eq!(peer_map.get(&ids.1), Some(&entity), "{side:?}");

        // A `Linking` on a linked link is undone, so its connection stays connected.
        app.world_mut().entity_mut(entity).insert(Linking);
        app.world_mut().flush();
        assert_eq!(states(&app), [false, true, false], "{side:?}");

        app.world_mut().entity_mut(entity).insert(Unlinked {
            reason: UnlinkReason::TimedOut,
        });
        app.world_mut().flush();
        assert_eq!(states(&app), [false, false, true], "{side:?}");
        assert!(
            app.world()
                .resource::<NetworkingState>()
                .peer_map
                .is_empty(),
            "{side:?}"
        );
    }
}

/// The link's reason becomes the connection's: a link this end closed is a disconnect it
/// requested, and any other is a failure. A connection already disconnected keeps its reason.
#[test]
fn a_link_failure_keeps_its_reason() {
    let code = AppCode::new(AppCode::FIRST);
    let cases = [
        (
            UnlinkReason::ClosedByPeer(code),
            DisconnectedReason::LinkFailed(UnlinkReason::ClosedByPeer(code)),
        ),
        (
            UnlinkReason::Closed(code),
            DisconnectedReason::UserRequested(code),
        ),
    ];
    for side in SIDES {
        for (unlink, reason) in cases {
            let mut app = app();
            let entity = side.spawn(&mut app);
            app.world_mut()
                .entity_mut(entity)
                .insert(Unlinked { reason: unlink });
            app.world_mut().flush();
            assert_eq!(
                disconnected(&app, entity),
                Some(reason),
                "{side:?} {unlink:?}"
            );

            app.world_mut().entity_mut(entity).insert(Linking);
            app.world_mut().entity_mut(entity).insert(Disconnected {
                reason: DisconnectedReason::UserRequested(code),
            });
            app.world_mut().entity_mut(entity).insert(Unlinked {
                reason: UnlinkReason::TimedOut,
            });
            app.world_mut().flush();
            assert_eq!(
                disconnected(&app, entity),
                Some(DisconnectedReason::UserRequested(code)),
                "{side:?} {unlink:?}"
            );
        }
    }
}

/// A `Disconnect` takes a connection of either side down at the end of the frame: until then
/// it is disconnecting with the first disconnect's code and its link stays, and the frame's end
/// reports the code as requested and closes the link with it, once.
#[test]
fn a_disconnect_ends_a_connection_at_the_end_of_the_frame_with_its_first_code() {
    let [code, later] = [2, 3].map(|n| AppCode::new(AppCode::FIRST + n));
    for side in SIDES {
        let mut app = app();
        let entity = side.spawn(&mut app);
        app.world_mut().entity_mut(entity).insert(Linked);
        app.world_mut().flush();

        for reason in [code, later] {
            app.world_mut().trigger(Disconnect { entity, reason });
            app.world_mut().flush();
        }
        let held = app.world().entity(entity);
        assert_eq!(
            held.get::<Disconnecting>().map(|ending| ending.reason),
            Some(code),
            "{side:?}"
        );
        assert!(held.contains::<Linked>(), "{side:?}");
        assert!(!held.contains::<Connected>(), "{side:?}");
        assert_eq!(app.world().resource::<Unlinks>().0, [], "{side:?}");

        app.update();
        assert_eq!(
            disconnected(&app, entity),
            Some(DisconnectedReason::UserRequested(code)),
            "{side:?}"
        );
        assert_eq!(
            app.world()
                .get::<Unlinked>(entity)
                .map(|unlinked| unlinked.reason),
            Some(UnlinkReason::Closed(code)),
            "{side:?}"
        );
        let unlinks = [(entity, UnlinkReason::Closed(code))];
        assert_eq!(app.world().resource::<Unlinks>().0, unlinks, "{side:?}");

        // A disconnected connection takes no disconnect, and a later frame unlinks nothing more.
        app.world_mut().trigger(Disconnect {
            entity,
            reason: later,
        });
        app.update();
        assert!(!app.world().entity(entity).contains::<Disconnecting>());
        assert_eq!(app.world().resource::<Unlinks>().0, unlinks, "{side:?}");
    }
}

/// A connection that links while it disconnects, as a client told to disconnect while it
/// connects, stays disconnecting, and the frame's end closes the link it opened.
#[test]
fn a_connection_that_links_while_it_disconnects_ends_with_its_frame() {
    let code = AppCode::new(AppCode::FIRST + 4);
    for side in SIDES {
        let mut app = app();
        let entity = side.spawn(&mut app);
        app.world_mut().entity_mut(entity).insert(Linking);
        app.world_mut().trigger(Disconnect {
            entity,
            reason: code,
        });
        app.world_mut().flush();
        app.world_mut().entity_mut(entity).insert(Linked);
        app.world_mut().flush();
        let held = app.world().entity(entity);
        assert!(held.contains::<Disconnecting>(), "{side:?}");
        assert!(!held.contains::<Connected>(), "{side:?}");

        app.update();
        assert_eq!(
            disconnected(&app, entity),
            Some(DisconnectedReason::UserRequested(code)),
            "{side:?}"
        );
        assert_eq!(
            app.world().resource::<Unlinks>().0,
            [(entity, UnlinkReason::Closed(code))],
            "{side:?}"
        );
    }
}

/// An entity that is no connection, as a server's own, takes no connection state from its
/// link's, and no disconnect.
#[test]
fn a_server_takes_no_connection_state() {
    let mut app = app();
    let server = app.world_mut().spawn(Server).id();
    app.world_mut().entity_mut(server).insert(Linking);
    app.world_mut().entity_mut(server).insert(Linked);
    app.world_mut().trigger(Disconnect::from(server));
    app.world_mut().flush();
    app.world_mut().entity_mut(server).insert(Unlinked {
        reason: UnlinkReason::TimedOut,
    });
    app.update();

    let held = app.world().entity(server);
    assert!(!held.contains::<Connecting>());
    assert!(!held.contains::<Connected>());
    assert!(!held.contains::<Disconnecting>());
    assert!(!held.contains::<Disconnected>());
}
