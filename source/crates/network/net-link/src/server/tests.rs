use bevy_app::App;

use super::*;
use crate::link::Link;
use crate::link_plugin::LinkPlugin;
use crate::link_state::Linked;
use crate::server_link_plugin::ServerLinkPlugin;

#[derive(Debug, Resource, Default)]
struct UnlinkedChildren(Vec<Entity>);

fn record_unlink(trigger: On<'_, '_, Unlink>, mut unlinked: ResMut<'_, UnlinkedChildren>) {
    unlinked.0.push(trigger.entity);
}

#[test]
fn an_unlinked_server_unlinks_each_of_its_links() {
    let mut app = App::new();
    app.add_plugins((LinkPlugin, ServerLinkPlugin));
    app.init_resource::<UnlinkedChildren>();
    app.add_observer(record_unlink);

    let server = app.world_mut().spawn((Server, Linked)).id();
    let child = app
        .world_mut()
        .spawn((LinkOf { server }, Link::default(), Linked))
        .id();

    app.world_mut().entity_mut(server).insert(Unlinked {
        reason: UnlinkReason::TimedOut,
    });
    app.update();

    let unlinked = &app.world().resource::<UnlinkedChildren>().0;
    assert_eq!(unlinked, &[child]);
    // The child reports its server's stop, not the server's own reason, and stays for the
    // connection layer to end.
    assert_eq!(
        app.world()
            .get::<Unlinked>(child)
            .map(|unlinked| unlinked.reason),
        Some(UnlinkReason::ServerStopped)
    );
}

/// A server keeps its marker when its last link goes, and holds no `Links` then; a server
/// that goes takes its links with it.
#[test]
fn a_server_outlives_its_last_link_and_takes_its_links_with_it() {
    let mut world = World::new();
    let server = world.spawn(Server).id();
    let [first, second] = [(); 2].map(|()| world.spawn(LinkOf { server }).id());
    assert_eq!(world.get::<Links>(server).unwrap().0, [first, second]);

    world.despawn(first);
    assert_eq!(world.get::<Links>(server).unwrap().0, [second]);
    world.despawn(second);
    assert!(world.get::<Links>(server).is_none());
    assert!(world.get::<Server>(server).is_some());

    let link = world.spawn(LinkOf { server }).id();
    assert_eq!(world.get::<Links>(server).unwrap().0, [link]);
    world.despawn(server);
    assert!(world.get_entity(link).is_err());
}
