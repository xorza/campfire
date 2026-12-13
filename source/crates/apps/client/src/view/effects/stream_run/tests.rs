use std::num::NonZeroU8;

use campfire_actions::ShotDamage;
use campfire_math::Num;
use campfire_projectiles::Payload;
use campfire_sim::IdAllocator;
use campfire_values::{DamageKind, NameId, Rank};

use super::*;

/// A stream of the first group, 2 m wide, its texture twice a shot, scrolled a quarter a second.
const PLAY: StreamPlay = StreamPlay {
    group: 0,
    width: 2.0,
    tiles: 0.5,
    scroll: 0.25,
    shots: None,
};

/// A shot of `action` by `source` homing on `target`.
fn shot(source: StableId, action: ActionId, target: StableId) -> Projectile {
    let payload = Payload::Attack(ShotDamage {
        action,
        amount: Num::ONE,
        outer: None,
        kind: DamageKind::new(0),
        rank: Rank::FIRST,
        roll: Num::ZERO,
    });
    Projectile::new(source, Flight::Homing { target }, payload).unwrap()
}

fn root(raw: u32) -> Entity {
    Entity::from_raw_u32(raw).unwrap()
}

/// The place of each root of `placed`, none for another, each `x` metres along `x`.
fn places(placed: &[(u32, f32)]) -> impl Fn(Entity) -> Option<Vec3> + '_ {
    |entity| {
        let found = placed.iter().find(|&&(raw, _)| root(raw) == entity);
        found.map(|&(_, x)| Vec3::new(x, 0.0, 0.0))
    }
}

#[test]
fn a_stream_draws_a_strip_through_its_shots_and_breaks_where_its_aim_changes_or_a_shot_goes() {
    let mut ids = IdAllocator::default();
    let [source, first, second, other] = [(); 4].map(|()| ids.allocate());
    let fire = ActionId::at(0);
    let mut run = StreamRun::new(1);
    let add = |run: &mut StreamRun, raw, target| {
        run.add(StreamShot {
            root: root(raw),
            projectile: &shot(source, fire, target),
            play: PLAY,
        });
    };
    for raw in 1..=3 {
        add(&mut run, raw, first);
    }
    // The eye over the middle shot: at each shot the strip runs along `x` and faces up `z`, so
    // its side is `along × to_eye`, normalized, by half the width: at the first,
    // (10, 0, 0) × (10, 0, 10) = (0, −100, 0), so (0, −1, 0); at the middle, of the shots on
    // either side, (20, 0, 0) × (0, 0, 10) = (0, −200, 0); at the last, (10, 0, 0) × (−10, 0,
    // 10) = (0, −100, 0); each (0, −1, 0). After 3 s its texture scrolled 0.75, so `v` is
    // 0.75 + 0.5 a shot: 0.75, 1.25, 1.75.
    let view = StreamView {
        eye: Vec3::new(10.0, 0.0, 10.0),
        seconds: 3.0,
    };
    let three = [(1, 0.0), (2, 10.0), (3, 20.0)];
    run.build(view, places(&three));
    let group = run.group_mut(0).clone();
    assert_eq!(
        group.positions,
        [
            [0.0, 1.0, 0.0],
            [0.0, -1.0, 0.0],
            [10.0, 1.0, 0.0],
            [10.0, -1.0, 0.0],
            [20.0, 1.0, 0.0],
            [20.0, -1.0, 0.0]
        ]
    );
    assert_eq!(
        group.uvs,
        [
            [0.0, 0.75],
            [1.0, 0.75],
            [0.0, 1.25],
            [1.0, 1.25],
            [0.0, 1.75],
            [1.0, 1.75]
        ]
    );
    assert_eq!(group.colors, [[1.0; 4]; 6]);
    assert_eq!(group.indices, [0, 1, 2, 2, 1, 3, 2, 3, 4, 4, 3, 5]);
    // A shot at the second target follows a hole: alone past it, it draws nothing, and the
    // strip before it stays; a second shot at it draws a second strip, of its own vertices.
    add(&mut run, 4, second);
    let five = [(1, 0.0), (2, 10.0), (3, 20.0), (4, 30.0), (5, 40.0)];
    run.build(view, places(&five));
    assert_eq!(run.group_mut(0).positions.len(), 6);
    add(&mut run, 5, second);
    run.build(view, places(&five));
    let group = run.group_mut(0).clone();
    assert_eq!(group.positions.len(), 10);
    assert_eq!(group.positions[6..8], [[30.0, 1.0, 0.0], [30.0, -1.0, 0.0]]);
    assert_eq!(
        group.uvs[6..],
        [[0.0, 0.75], [1.0, 0.75], [0.0, 1.25], [1.0, 1.25]]
    );
    assert_eq!(group.indices[12..], [6, 7, 8, 8, 7, 9]);
    // The first shot gone, the stream drops it from its front; the third gone, of the middle,
    // breaks the first strip, whose second shot alone draws nothing. Its `v` counts from its run.
    let culled = [(2, 10.0), (4, 30.0), (5, 40.0)];
    run.build(view, places(&culled));
    assert_eq!(run.streams[0].shots.len(), 5);
    assert_eq!(run.group_mut(0).positions.len(), 4);
    // Every shot gone, the stream goes, and its group holds no vertex.
    run.build(view, places(&[]));
    assert!(run.streams.is_empty());
    assert!(run.group_mut(0).positions.is_empty());
    assert!(run.group_mut(0).indices.is_empty());
    // Another target, of another source or another action, is a stream of its own.
    let add_of = |run: &mut StreamRun, raw, source, action| {
        run.add(StreamShot {
            root: root(raw),
            projectile: &shot(source, action, other),
            play: PLAY,
        });
    };
    add_of(&mut run, 6, source, fire);
    add_of(&mut run, 7, other, fire);
    add_of(&mut run, 8, source, ActionId::at(1));
    assert_eq!(run.streams.len(), 3);
}

#[test]
fn a_stream_holds_its_newest_entries_and_draws_its_newest_shots() {
    // 25 shots, past the 20 entries a stream holds: the oldest 5 go.
    let mut ids = IdAllocator::default();
    let [source, target] = [(); 2].map(|()| ids.allocate());
    let play = StreamPlay {
        shots: NonZeroU8::new(2),
        ..PLAY
    };
    let mut run = StreamRun::new(1);
    for raw in 1..=25 {
        run.add(StreamShot {
            root: root(raw),
            projectile: &shot(source, ActionId::at(0), target),
            play,
        });
    }
    let kept: Vec<Entity> = run.streams[0]
        .shots
        .iter()
        .map(|shot| shot.unwrap())
        .collect();
    assert_eq!(kept, (6..=25).map(root).collect::<Vec<_>>());
    // Of the 20, it draws the newest 2 alone: one strip, 4 vertices, along `x` at 24 and 25.
    let placed: Vec<(u32, f32)> = (6..=25)
        .map(|raw| (raw, f32::from(u16::try_from(raw).unwrap())))
        .collect();
    let view = StreamView {
        eye: Vec3::new(0.0, 0.0, 10.0),
        seconds: 0.0,
    };
    run.build(view, places(&placed));
    let group = run.group_mut(0);
    let xs: Vec<f32> = group.positions.iter().map(|point| point[0]).collect();
    assert_eq!(xs, [24.0, 24.0, 25.0, 25.0]);
    assert_eq!(group.indices, [0, 1, 2, 2, 1, 3]);
}
