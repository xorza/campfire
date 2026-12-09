use bevy_replicon::prelude::{AuthMethod, RepliconSharedPlugin};
use bevy_replicon::server::ServerPlugin;
use bevy_state::app::StatesPlugin;

use super::*;
use crate::inheritance_plugin::InheritancePlugin;
use crate::room_id::RoomId;
use crate::rooms::Rooms;

fn app_with_hierarchy_plugin() -> App {
    let mut app = App::default();
    app.add_plugins(StatesPlugin);
    app.init_resource::<bevy_time::Time>();
    app.add_plugins(RepliconSharedPlugin {
        auth_method: AuthMethod::None,
    });
    app.add_plugins(ServerPlugin::default());
    app.add_plugins(HierarchySendPlugin);
    app.add_plugins(InheritancePlugin);
    app
}

/// A child the server holds disabled, as a rider, attaches to its root as an enabled one, with
/// the child below it; and so do the children of a root held disabled.
#[test]
fn a_disabled_child_attaches_to_its_root_and_a_disabled_root_attaches_its_children() {
    let mut app = app_with_hierarchy_plugin();
    let root = app.world_mut().spawn(Replicate::to_links([])).id();
    let below = app.world_mut().spawn_empty().id();
    let rides = app.world_mut().spawn(Disabled).add_child(below).id();
    app.world_mut().entity_mut(root).add_child(rides);
    let carried = app.world_mut().spawn_empty().id();
    let held = app
        .world_mut()
        .spawn((Replicate::to_links([]), Disabled))
        .add_child(carried)
        .id();

    app.update();

    let like = |entity| {
        app.world()
            .get::<ReplicateLike>(entity)
            .map(|like| like.root)
    };
    assert_eq!([rides, below].map(like), [Some(root); 2]);
    assert_eq!(like(carried), Some(held));
}

/// A change to the `Children` of an entity with `ReplicationMarker` attaches every child to its
/// root.
#[test]
fn a_children_change_attaches_every_child_to_its_root() {
    let mut app = app_with_hierarchy_plugin();

    let grandparent = app.world_mut().spawn(Replicate::to_links([])).id();
    // parent with no ReplicationMarker: ReplicateLike should be added
    let grandchild_1 = app.world_mut().spawn_empty().id();
    let child_1 = app.world_mut().spawn_empty().id();
    let parent_1 = app.world_mut().spawn_empty().add_child(child_1).id();

    // parent with ReplicationMarker: it is attached like any other child, and
    // its whole subtree inherits from the ultimate root (flattening)
    let child_2a = app.world_mut().spawn_empty().id();
    let child_2b = app.world_mut().spawn(Replicate::default()).id();
    let grandchild_2b = app.world_mut().spawn_empty().id();
    let child_2c = app
        .world_mut()
        .spawn(ReplicateLike { root: grandparent })
        .id();
    let parent_2 = app
        .world_mut()
        .spawn(Replicate::default())
        .add_children(&[child_2a, child_2b, child_2c])
        .id();

    // parent has Replicate::to_links([]) and DisableReplicate so ReplicateLike is not added
    let child_3a = app.world_mut().spawn_empty().id();
    let child_3b = app
        .world_mut()
        .spawn(ReplicateLike { root: grandparent })
        .id();
    let parent_3 = app
        .world_mut()
        .spawn((Replicate::to_links([]), DisableReplicateHierarchy))
        .add_children(&[child_3a, child_3b])
        .id();

    // parent has DisableReplicate so ReplicateLike is not added
    let child_4 = app.world_mut().spawn_empty().id();
    let parent_4 = app
        .world_mut()
        .spawn(DisableReplicateHierarchy)
        .add_child(child_4)
        .id();

    // add Children to the entity which already has Replicate::to_links([])
    app.world_mut()
        .entity_mut(grandparent)
        .add_children(&[parent_1, parent_2, parent_3, parent_4]);

    // flush commands
    app.update();

    // Add grandchildren which should also get ReplicateLike
    app.world_mut().entity_mut(parent_1).add_child(grandchild_1);
    app.world_mut()
        .entity_mut(child_2b)
        .add_child(grandchild_2b);

    app.update();

    assert_eq!(
        app.world().get::<ReplicateLike>(parent_1).unwrap().root,
        grandparent
    );
    assert_eq!(
        app.world().get::<ReplicateLike>(child_1).unwrap().root,
        grandparent
    );

    // parent_2 is attached despite its own `Replicate`, which it keeps as an override
    assert_eq!(
        app.world().get::<ReplicateLike>(parent_2).unwrap().root,
        grandparent
    );
    assert!(app.world().get::<Replicate>(parent_2).is_some());
    assert!(app.world().get::<Overridden<Replicate>>(parent_2).is_some());
    // the whole subtree inherits from the ultimate root (flattening):
    // child_2a follows the grandparent's `Replicate`, child_2b keeps its own
    assert_eq!(
        app.world().get::<ReplicateLike>(child_2a).unwrap().root,
        grandparent
    );
    assert_eq!(
        app.world().get::<Replicate>(child_2a),
        Some(&Replicate::to_links([]))
    );
    assert!(app.world().get::<Overridden<Replicate>>(child_2a).is_none());
    assert_eq!(
        app.world().get::<ReplicateLike>(child_2b).unwrap().root,
        grandparent
    );
    assert!(app.world().get::<Replicate>(child_2b).is_some());
    assert!(app.world().get::<Overridden<Replicate>>(child_2b).is_some());
    // manually added attachments are preserved, not overwritten
    assert_eq!(
        app.world().get::<ReplicateLike>(child_2c).unwrap().root,
        grandparent
    );

    assert!(app.world().get::<ReplicateLike>(parent_3).is_none());
    assert!(app.world().get::<ReplicateLike>(child_3a).is_none());
    // the parent had DisableReplicateHierarchy so the existing ReplicateLike is not overwritten
    assert_eq!(
        app.world().get::<ReplicateLike>(child_3b).unwrap().root,
        grandparent
    );

    // DisableReplicateHierarchy means that ReplicateLike is not added and is not added
    // on the entity itself either
    assert!(app.world().get::<ReplicateLike>(parent_4).is_none());
    assert!(app.world().get::<ReplicateLike>(child_4).is_none());

    // The grandchild should replicate like its parent -> grandparent
    assert_eq!(
        app.world().get::<ReplicateLike>(grandchild_1).unwrap().root,
        grandparent
    );
    // ...even below a child with its own `Replicate`: overrides are
    // per-entity, inheritance always comes from the ultimate root
    assert_eq!(
        app.world()
            .get::<ReplicateLike>(grandchild_2b)
            .unwrap()
            .root,
        grandparent
    );
}

/// A `ReplicationMarker` added to an entity that already has children attaches them to their root.
#[test]
fn a_replication_marker_attaches_the_children_below_it() {
    let mut app = app_with_hierarchy_plugin();

    let grandparent = app.world_mut().spawn_empty().id();
    // parent with no ReplicationMarker: ReplicateLike should be added
    let child_1 = app.world_mut().spawn_empty().id();
    let parent_1 = app.world_mut().spawn_empty().add_child(child_1).id();

    // parent with ReplicationMarker: the root ReplicateLike shouldn't be added
    // but the intermediary ReplicateLike should be added to child 2a
    let child_2a = app.world_mut().spawn_empty().id();
    let child_2b = app.world_mut().spawn(Replicate::default()).id();
    let child_2c = app
        .world_mut()
        .spawn(ReplicateLike { root: grandparent })
        .id();
    let parent_2 = app
        .world_mut()
        .spawn(Replicate::default())
        .add_children(&[child_2a, child_2b, child_2c])
        .id();

    // parent has ReplicationMarker and DisableReplicate so ReplicateLike is not added
    let child_3a = app.world_mut().spawn_empty().id();
    let child_3b = app
        .world_mut()
        .spawn(ReplicateLike { root: grandparent })
        .id();
    let parent_3 = app
        .world_mut()
        .spawn((Replicate::to_links([]), DisableReplicateHierarchy))
        .add_children(&[child_3a, child_3b])
        .id();

    // parent has DisableReplicate so ReplicateLike is not added
    let child_4 = app.world_mut().spawn_empty().id();
    let parent_4 = app
        .world_mut()
        .spawn(DisableReplicateHierarchy)
        .add_child(child_4)
        .id();

    app.world_mut()
        .entity_mut(grandparent)
        .add_children(&[parent_1, parent_2, parent_3, parent_4]);
    // add ReplicationMarker to an entity that already has children
    app.world_mut()
        .entity_mut(grandparent)
        .insert(Replicate::to_links([]));

    // flush commands
    app.update();
    assert_eq!(
        app.world().get::<ReplicateLike>(parent_1).unwrap().root,
        grandparent
    );
    assert_eq!(
        app.world().get::<ReplicateLike>(child_1).unwrap().root,
        grandparent
    );

    // parent_2 is attached despite its own `Replicate`, which it keeps as an override
    assert_eq!(
        app.world().get::<ReplicateLike>(parent_2).unwrap().root,
        grandparent
    );
    assert!(app.world().get::<Replicate>(parent_2).is_some());
    assert!(app.world().get::<Overridden<Replicate>>(parent_2).is_some());
    assert_eq!(
        app.world().get::<ReplicateLike>(child_2a).unwrap().root,
        grandparent
    );
    assert_eq!(
        app.world().get::<ReplicateLike>(child_2b).unwrap().root,
        grandparent
    );
    assert!(app.world().get::<Replicate>(child_2b).is_some());
    assert!(app.world().get::<Overridden<Replicate>>(child_2b).is_some());
    // manually added attachments are preserved, not overwritten
    assert_eq!(
        app.world().get::<ReplicateLike>(child_2c).unwrap().root,
        grandparent
    );

    assert!(app.world().get::<ReplicateLike>(parent_3).is_none());
    assert!(app.world().get::<ReplicateLike>(child_3a).is_none());
    // the parent had DisableReplicateHierarchy so the existing ReplicateLike is not overwritten
    assert_eq!(
        app.world().get::<ReplicateLike>(child_3b).unwrap().root,
        grandparent
    );

    // DisableReplicateHierarchy means that ReplicateLike is not added and is not added
    // on the entity itself either
    assert!(app.world().get::<ReplicateLike>(parent_4).is_none());
    assert!(app.world().get::<ReplicateLike>(child_4).is_none());
}

/// A root that stops replicating takes its members' copies of its `Replicate` with it, and
/// their attachments; a member's own `Replicate` stays.
#[test]
fn a_root_that_stops_replicating_clears_its_members_copies() {
    let mut app = app_with_hierarchy_plugin();
    let cloned = app.world_mut().spawn_empty().id();
    let own = app.world_mut().spawn(Replicate::default()).id();
    let root = app
        .world_mut()
        .spawn(Replicate::to_links([]))
        .add_children(&[cloned, own])
        .id();
    app.update();
    assert!(app.world().entity(cloned).contains::<Replicate>());
    assert!(
        !app.world()
            .entity(cloned)
            .contains::<Overridden<Replicate>>()
    );

    app.world_mut().entity_mut(root).remove::<Replicate>();
    app.update();

    let cloned = app.world().entity(cloned);
    assert!(!cloned.contains::<Replicate>());
    assert!(!cloned.contains::<ReplicateLike>());
    let own = app.world().entity(own);
    assert!(own.contains::<Replicate>());
    assert!(!own.contains::<ReplicateLike>());
}

/// A child that leaves its parent leaves its root: a member with only a copy of the root's
/// `Replicate` loses it and its `ReplicateLike`, and a member with a `Replicate` of its own becomes
/// the root of its subtree.
#[test]
fn an_unparented_child_leaves_its_root() {
    let mut app = app_with_hierarchy_plugin();
    let grandchild = app.world_mut().spawn_empty().id();
    let own = app
        .world_mut()
        .spawn(Replicate::default())
        .add_child(grandchild)
        .id();
    let cloned_grandchild = app.world_mut().spawn_empty().id();
    let cloned = app
        .world_mut()
        .spawn_empty()
        .add_child(cloned_grandchild)
        .id();
    let root = app
        .world_mut()
        .spawn(Replicate::to_links([]))
        .add_children(&[own, cloned])
        .id();
    app.update();
    assert_eq!(
        app.world().get::<ReplicateLike>(grandchild).unwrap().root,
        root
    );

    app.world_mut().entity_mut(own).remove::<ChildOf>();
    app.world_mut().entity_mut(cloned).remove::<ChildOf>();
    app.update();

    assert!(app.world().get::<ReplicateLike>(own).is_none());
    assert_eq!(
        app.world().get::<ReplicateLike>(grandchild).unwrap().root,
        own
    );
    for entity in [cloned, cloned_grandchild] {
        let entity = app.world().entity(entity);
        assert!(!entity.contains::<ReplicateLike>());
        assert!(!entity.contains::<Replicate>());
        assert!(!entity.contains::<Overridden<Replicate>>());
    }
}

/// `DisableReplicateHierarchy` added to an attached member detaches it and its subtree, as it does
/// for a member that has it when it joins.
#[test]
fn a_later_disable_detaches_the_subtree() {
    let mut app = app_with_hierarchy_plugin();
    let grandchild = app.world_mut().spawn_empty().id();
    let child = app.world_mut().spawn_empty().add_child(grandchild).id();
    app.world_mut()
        .spawn(Replicate::to_links([]))
        .add_child(child);
    app.update();
    assert!(app.world().get::<ReplicateLike>(grandchild).is_some());

    app.world_mut()
        .entity_mut(child)
        .insert(DisableReplicateHierarchy);
    app.update();

    for entity in [child, grandchild] {
        let entity = app.world().entity(entity);
        assert!(!entity.contains::<ReplicateLike>());
        assert!(!entity.contains::<Replicate>());
    }

    // Its removal attaches the subtree to the root again.
    app.world_mut()
        .entity_mut(child)
        .remove::<DisableReplicateHierarchy>();
    app.update();
    for entity in [child, grandchild] {
        assert!(
            app.world().get::<ReplicateLike>(entity).is_some(),
            "{entity:?}"
        );
    }
}

/// A child moved to another parent follows the new root's aspects, and keeps the ones it
/// overrides.
#[test]
fn a_reparented_child_follows_its_new_root() {
    let mut app = app_with_hierarchy_plugin();
    let root_a = app
        .world_mut()
        .spawn((Replicate::to_links([]), Rooms::single(RoomId(0))))
        .id();
    let root_b = app
        .world_mut()
        .spawn((Replicate::default(), Rooms::single(RoomId(1))))
        .id();
    let plain = app.world_mut().spawn(ChildOf(root_a)).id();
    let dummy = app.world_mut().spawn_empty().id();
    let own = app
        .world_mut()
        .spawn((
            ChildOf(root_a),
            Replicate::to_links([dummy]),
            Rooms::single(RoomId(2)),
        ))
        .id();
    app.update();
    assert_eq!(
        app.world().get::<Rooms>(plain),
        Some(&Rooms::single(RoomId(0)))
    );

    app.world_mut().entity_mut(plain).insert(ChildOf(root_b));
    app.world_mut().entity_mut(own).insert(ChildOf(root_b));
    app.update();

    let plain = app.world().entity(plain);
    assert_eq!(plain.get::<ReplicateLike>().unwrap().root, root_b);
    assert_eq!(plain.get::<Replicate>(), Some(&Replicate::default()));
    assert_eq!(plain.get::<Rooms>(), Some(&Rooms::single(RoomId(1))));
    assert!(!plain.contains::<Overridden<Replicate>>());
    assert!(!plain.contains::<Overridden<Rooms>>());
    let own = app.world().entity(own);
    assert_eq!(own.get::<ReplicateLike>().unwrap().root, root_b);
    assert_eq!(own.get::<Replicate>(), Some(&Replicate::to_links([dummy])));
    assert_eq!(own.get::<Rooms>(), Some(&Rooms::single(RoomId(2))));
    assert!(own.contains::<Overridden<Replicate>>());
    assert!(own.contains::<Overridden<Rooms>>());

    // Moved under a parent that replicates not, the plain child leaves its root, as a child that
    // leaves its parent does.
    let plain = plain.id();
    let bare = app.world_mut().spawn_empty().id();
    app.world_mut().entity_mut(plain).insert(ChildOf(bare));
    app.update();
    let plain = app.world().entity(plain);
    assert!(!plain.contains::<ReplicateLike>());
    assert!(!plain.contains::<Replicate>());
}
