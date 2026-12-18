use campfire_geometry::{BodyBox, Radius};
use campfire_sim::IdAllocator;
use campfire_units::Surfaces;

use super::*;

fn body(id: StableId, x: i64, z: i64, radius: Num) -> IndexedBody {
    IndexedBody {
        id,
        position: Vec3::new(Num::int(x), Num::ZERO, Num::int(z)),
        shape: Shape::Circle(Radius::new(radius).unwrap()),
        layers: Layer::FIRST.into(),
        opening: BodyOpening::NONE,
    }
}

/// The bodies of `layer` a search of `reach` round `(x, z)` meets, by stable id, each once.
fn near_on(statics: &BodyIndex, layer: Layer, x: i64, z: i64, reach: Num) -> Vec<StableId> {
    let mut found = Vec::new();
    statics.near(
        layer,
        Vec3::new(Num::int(x), Num::ZERO, Num::int(z)),
        reach,
        |body| {
            assert!(body.layers.holds(layer));
            found.push(body.id);
        },
    );
    let count = found.len();
    found.sort_unstable();
    found.dedup();
    assert_eq!(found.len(), count, "each body once");
    found
}

fn near(statics: &BodyIndex, x: i64, z: i64, reach: Num) -> Vec<StableId> {
    near_on(statics, Layer::FIRST, x, z, reach)
}

#[test]
fn the_index_finds_each_body_near_once_and_follows_its_changes() {
    let mut index = BodyIndex::default();
    let mut ids = IdAllocator::default();
    let (wide, small, far) = (ids.allocate(), ids.allocate(), ids.allocate());
    // A body of 5 m at the origin, one of 1 m at (3, 3), and one of 1 m at (40, 0).
    let bodies = [
        body(wide, 0, 0, Num::int(5)),
        body(small, 3, 3, Num::ONE),
        body(far, 40, 0, Num::ONE),
    ];
    assert!(index.update(&bodies));
    assert_eq!(index.len(), 3);
    assert_eq!(index.added(), bodies);
    assert!(!index.update(&bodies));
    assert_eq!(index.added(), []);

    // A search meets every body that comes within its reach, and may meet others: round (3, 3)
    // by 1 m, the small body and the wide one, 4.25 m off and 5 m wide; round (39, 2) by 2 m,
    // the far one; and the three within 41 m of (20, 0).
    let holds = |index: &BodyIndex, (x, z, reach): (i64, i64, i64), ids: &[StableId]| {
        let met = near(index, x, z, Num::int(reach));
        ids.iter().all(|id| met.binary_search(id).is_ok())
    };
    assert!(holds(&index, (3, 3, 1), &[wide, small]));
    assert!(holds(&index, (39, 2, 2), &[far]));
    assert!(holds(&index, (20, 0, 41), &[wide, small, far]));

    // The wide body moves to (40, 20): it is taken away and put in again; the small body
    // goes, and a new one comes.
    let new = ids.allocate();
    let moved = [
        body(wide, 40, 20, Num::int(5)),
        body(far, 40, 0, Num::ONE),
        body(new, -10, -10, Num::ONE),
    ];
    assert!(index.update(&moved));
    assert_eq!(index.removed(), [bodies[0], bodies[1]]);
    assert_eq!(index.added(), [moved[0], moved[2]]);
    assert!(!near(&index, 3, 3, Num::ONE).contains(&small));
    assert!(holds(&index, (40, 16, 1), &[wide]));
    assert!(holds(&index, (-10, -10, 1), &[new]));

    // A body of another layer at (−10, −10), and one beside it at (−9, −10): each layer's
    // query finds only its own, and a walker of 1 m along x through both meets only its own.
    let (air, above) = (Layer::new(1), ids.allocate());
    let layered = [
        moved[0],
        moved[1],
        moved[2],
        IndexedBody {
            layers: air.into(),
            ..body(above, -9, -10, Num::ONE)
        },
    ];
    assert!(index.update(&layered));
    assert!(holds(&index, (-10, -10, 1), &[new]));
    assert_eq!(near_on(&index, air, -10, -10, Num::ONE), [above]);
    assert_eq!(near_on(&index, Layer::new(2), -10, -10, Num::ONE), []);
    let at = |x| Vec3::new(Num::int(x), Num::ZERO, Num::int(-13));
    let (beside, past) = (Segment::new(at(-12), at(-7)), Segment::new(at(30), at(31)));
    for (layer, blocked) in [(Layer::FIRST, true), (air, true), (Layer::new(2), false)] {
        let walker = Walker {
            layer,
            radius: Distance::new(Num::int(3)).unwrap(),
            tramples: false,
            surfaces: Surfaces::FIRST,
        };
        // 3 m from each center to the segment along z = −13: within the radii's 1 + 3 = 4 m.
        assert_eq!(index.blocks(beside, walker), blocked, "{layer:?}");
        assert!(!index.blocks(past, walker));
    }
    assert!(index.update(&moved));

    assert!(index.update(&[]));
    assert_eq!((index.len(), index.is_filled()), (0, true));
    assert_eq!(index.removed(), moved);
    assert_eq!(near(&index, 40, 16, Num::int(100)), []);

    // A 1,117 × 100 m box, a Zero Hour bridge: a walker at its corner finds it, and one along
    // its side is blocked by it.
    let mut index = BodyIndex::default();
    let sides = [Num::int(1117), Num::int(100)];
    let bridge = IndexedBody {
        shape: Shape::Box(BodyBox::new(sides, Num::ZERO).unwrap()),
        ..body(ids.allocate(), 0, 0, Num::ZERO)
    };
    assert!(index.update(&[bridge]));
    assert_eq!(near(&index, 559, 50, Num::ONE), [bridge.id]);
    let walker = Walker {
        layer: Layer::FIRST,
        radius: Distance::new(Num::ONE).unwrap(),
        tramples: false,
        surfaces: Surfaces::FIRST,
    };
    let side = |z| Segment::new(Vec3::from((-500, 0, z)), Vec3::from((500, 0, z)));
    assert!(index.blocks(side(50), walker) && !index.blocks(side(52), walker));
    // The index cleared is as one no update filled, and holds no body.
    index.clear();
    assert_eq!((index.len(), index.is_filled()), (0, false));
    assert_eq!(near(&index, 559, 50, Num::ONE), []);
    assert_eq!((index.removed(), index.added()), (&[][..], &[][..]));
}

#[test]
fn a_search_meets_every_body_that_comes_within_its_reach() {
    // A lattice searched around many points: each body whose shape comes within the reach is
    // met, once, by a check of all; and a body blocks a segment exactly when one comes within
    // reach of it.
    let mut ids = IdAllocator::default();
    let (index, bodies) = lattice(&mut ids);
    // The same bodies put in by two updates, the second of every other one, meet the same.
    let mut twice = BodyIndex::default();
    let half: Vec<IndexedBody> = bodies.iter().copied().step_by(2).collect();
    assert!(twice.update(&half));
    assert!(twice.update(&bodies));
    assert_eq!(
        (twice.added().len(), twice.len()),
        (bodies.len() / 2, bodies.len())
    );
    for (x, z, reach) in [(0, 0, 1), (5, -7, 3), (-17, 11, 0), (13, 13, 6), (2, 19, 2)] {
        let reach = Num::int(reach);
        let met = near(&index, x, z, reach);
        assert_eq!(near(&twice, x, z, reach), met, "({x}, {z})");
        let around = Vec3::new(Num::int(x), Num::ZERO, Num::int(z));
        let within: Vec<StableId> = bodies
            .iter()
            .filter(|body| {
                body.position
                    .within_ground(around, reach + body.shape.bound())
            })
            .map(|body| body.id)
            .collect();
        assert!(!within.is_empty(), "({x}, {z})");
        for id in &within {
            assert!(met.binary_search(id).is_ok(), "({x}, {z}) {id:?}");
        }
        // And few others: no search meets half the lattice's 169.
        assert!(met.len() < 85, "({x}, {z}) {}", met.len());
        // `any_near` meets the same bodies, and stops at the first that holds.
        for body in &bodies {
            let found = index.any_near(Layer::FIRST, around, reach, |near| near.id == body.id);
            assert_eq!(found, met.binary_search(&body.id).is_ok(), "({x}, {z})");
        }
        let mut visits = 0;
        let any = index.any_near(Layer::FIRST, around, reach, |_| {
            visits += 1;
            true
        });
        assert_eq!((any, visits), (true, 1));
        assert!(!index.any_near(Layer::new(1), around, reach, |_| true));
        let point = |x: i64, z: i64| Vec3::new(Num::int(x), Num::ZERO, Num::int(z));
        let segment = Segment::new(point(x, z), point(x + 4, z - 2));
        let walker = Walker {
            layer: Layer::FIRST,
            radius: Distance::new(Num::ONE).unwrap(),
            tramples: false,
            surfaces: Surfaces::FIRST,
        };
        let reached = bodies.iter().any(|body| {
            segment.comes_closer(body.position, walker.radius.get() + body.shape.bound())
        });
        assert_eq!(index.blocks(segment, walker), reached, "({x}, {z})");
    }
    // A line's test says what it cost, the rows it searched and the bodies it tested: one that
    // counts no body tests every body along it and is not blocked, and one that counts each
    // stops at its first, at a lower cost.
    let point = |x: i64, z: i64| Vec3::new(Num::int(x), Num::ZERO, Num::int(z));
    let across = Segment::new(point(-18, -18), point(18, 18));
    let walker = Walker {
        layer: Layer::FIRST,
        radius: Distance::new(Num::ONE).unwrap(),
        tramples: false,
        surfaces: Surfaces::FIRST,
    };
    let none = index.blocks_where(across, walker, |_| false);
    let first = index.blocks_where(across, walker, |_| true);
    assert!(!none.blocked && first.blocked);
    assert!(
        first.work >= 2 && first.work < none.work,
        "{first:?} {none:?}"
    );
    assert!(none.work > 13 && none.work < 169 + 4 * 37, "{none:?}");
}

/// A lattice of bodies of 0 to 5 m, 3 m apart, 13 by 13.
fn lattice(ids: &mut IdAllocator) -> (BodyIndex, Vec<IndexedBody>) {
    let mut index = BodyIndex::default();
    let mut bodies = Vec::new();
    for row in -6_i64..=6 {
        for column in -6_i64..=6 {
            let radius = Num::from_bits((row * 7 + column * 3).rem_euclid(11) << 23);
            bodies.push(body(ids.allocate(), column * 3, row * 3, radius));
        }
    }
    assert!(index.update(&bodies));
    (index, bodies)
}

#[test]
fn a_segment_is_blocked_exactly_when_a_body_comes_closer_reach() {
    let mut ids = IdAllocator::default();
    let (index, bodies) = lattice(&mut ids);
    // Segments of every direction and length over the lattice, long diagonals, lines along an
    // axis and single points among them, with ends off the whole meters, for walkers up to the
    // index's widest: one blocks exactly when a body comes within reach of it.
    let mut state = 0xB10C_u64;
    let mut next = move |span: u64| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (state >> 33) % span
    };
    let quarter = Num::ONE.to_bits() / 4;
    // And small bodies, of 0 to a half meter, scattered on the quarter meters, so a near miss
    // falls on either side of a bucket's edge.
    let mut fine = BodyIndex::default();
    let mut scattered = Vec::new();
    for _ in 0..400 {
        let mut along = || Num::from_bits((next(161).cast_signed() - 80) * quarter);
        let at = Vec3::new(along(), Num::ZERO, along());
        scattered.push(IndexedBody {
            id: ids.allocate(),
            position: at,
            shape: Shape::Circle(
                Radius::new(Num::from_bits(next(3).cast_signed() * quarter)).unwrap(),
            ),
            layers: Layer::FIRST.into(),
            opening: BodyOpening::NONE,
        });
    }
    assert!(fine.update(&scattered));
    for case in 0..6000 {
        let (index, bodies) = if case % 2 == 0 {
            (&index, &bodies)
        } else {
            (&fine, &scattered)
        };
        let mut along = || Num::from_bits((next(161).cast_signed() - 80) * quarter);
        let from = Vec3::new(along(), Num::ZERO, along());
        let to = match case % 6 {
            0 => from,
            1 => Vec3::new(from.x, Num::ZERO, along()),
            2 => Vec3::new(along(), Num::ZERO, from.z),
            _ => Vec3::new(along(), Num::ZERO, along()),
        };
        let segment = Segment::new(from, to);
        let walker = Walker {
            layer: Layer::FIRST,
            radius: Distance::new(Num::from_bits((next(4).cast_signed() + 1) * quarter)).unwrap(),
            tramples: false,
            surfaces: Surfaces::FIRST,
        };
        let reached = bodies.iter().any(|body| {
            segment.comes_closer(body.position, walker.radius.get() + body.shape.bound())
        });
        assert_eq!(index.blocks(segment, walker), reached, "{from:?} {to:?}");
    }
}

#[test]
fn a_layer_whose_rows_spread_wide_still_meets_exactly_its_bodies() {
    // On the first layer two bodies 2¹⁸ m apart along z, rows far wider than the bodies; on the
    // second, a body near each. Each search meets the bodies of its layer near it, and a segment
    // along z meets those of its layer within reach.
    let mut ids = IdAllocator::default();
    let far = 1 << 18;
    let mut on = |layer: u8, z: i64| IndexedBody {
        layers: Layer::new(layer).into(),
        ..body(ids.allocate(), 0, z, Num::ONE)
    };
    let bodies = [on(0, 0), on(1, 2), on(0, far), on(1, far - 2)];
    let mut index = BodyIndex::default();
    assert!(index.update(&bodies));
    for (layer, z, expected) in [
        (0, 0, vec![bodies[0].id]),
        (1, 0, vec![bodies[1].id]),
        (0, far, vec![bodies[2].id]),
        (1, far, vec![bodies[3].id]),
        (0, far / 2, vec![]),
    ] {
        let met = near_on(&index, Layer::new(layer), 0, z, Num::int(3));
        assert_eq!(met, expected, "layer {layer} at {z}");
    }
    let point = |x: i64, z: i64| Vec3::new(Num::int(x), Num::ZERO, Num::int(z));
    let walker = |layer: u8| Walker {
        layer: Layer::new(layer),
        radius: Distance::new(Num::ONE).unwrap(),
        tramples: false,
        surfaces: Surfaces::FIRST,
    };
    // 4 m off the bodies' line, past their 1 m and the walker's 1 m; 1 m off, within them.
    assert!(!index.blocks(Segment::new(point(4, 0), point(4, far)), walker(0)));
    assert!(index.blocks(Segment::new(point(1, 0), point(1, far)), walker(0)));
    assert!(!index.blocks(Segment::new(point(0, 10), point(0, 20)), walker(1)));
}

#[test]
fn a_route_is_blocked_only_by_a_body_of_its_layer_the_last_update_put_in() {
    // A walker of 1 m from (0, 0) by (10, 0) to (10, 10). A post of 1 m at (5, 3) comes 3 m
    // from the first leg and 5 m from the second, past the two radii, 2 m; one at (12, 5)
    // comes 2 m from the second, not closer; one at (11, 5), 1 m. One on the second layer at
    // (5, 0) stands on the first leg, and blocks no walker of the first.
    let mut ids = IdAllocator::default();
    let mut post = |x, z, layer: Layer| IndexedBody {
        id: ids.allocate(),
        position: Vec3::from((x, 0, z)),
        shape: Shape::Circle(Radius::new(Num::ONE).unwrap()),
        layers: layer.into(),
        opening: BodyOpening::NONE,
    };
    let (far, touching, near, above) = (
        post(5, 3, Layer::FIRST),
        post(12, 5, Layer::FIRST),
        post(11, 5, Layer::FIRST),
        post(5, 0, Layer::new(1)),
    );
    let walker = Walker {
        layer: Layer::FIRST,
        radius: Distance::new(Num::ONE).unwrap(),
        tramples: false,
        surfaces: Surfaces::FIRST,
    };
    let legs = [
        Segment::new(Vec3::from((0, 0, 0)), Vec3::from((10, 0, 0))),
        Segment::new(Vec3::from((10, 0, 0)), Vec3::from((10, 0, 10))),
    ];
    let blocked = |index: &BodyIndex| legs.iter().any(|&leg| index.added_blocks(leg, walker));
    let mut index = BodyIndex::default();
    assert!(!index.is_filled());
    index.update(&[far, touching, above]);
    assert!(index.is_filled());
    assert!(!blocked(&index));
    // The near post put in blocks; once the next update puts nothing in, it stands and no longer
    // counts as put in, though `blocks` still finds it.
    index.update(&[far, touching, near]);
    assert!(blocked(&index));
    index.update(&[far, touching, near]);
    assert!(!blocked(&index));
    assert!(legs.iter().any(|&leg| index.blocks(leg, walker)));
}
