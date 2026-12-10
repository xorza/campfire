use campfire_geometry::{Radius, Shape};
use campfire_math::{Num, Vec3};
use campfire_sim::StableId;
use campfire_units::Layer;

use super::*;
use crate::broadphase::internals::{SceneUnit, scene, statics, walkers};

/// The pairs of `bodies`, sorted by stable id, a check of every pair finds, in its order, by
/// the stable ids of the two.
fn every_pair(bodies: &[SceneUnit]) -> Vec<[StableId; 2]> {
    let mut contacts = Vec::new();
    for first in 0..bodies.len() {
        for second in first + 1..bodies.len() {
            let near = match (bodies[first].collider(), bodies[second].collider()) {
                (Some(one), Some(other)) => one.near_walker(&other),
                (Some(walker), None) => walker.near_fixed(&bodies[second].indexed()),
                (None, Some(walker)) => walker.near_fixed(&bodies[first].indexed()),
                (None, None) => false,
            };
            if near {
                contacts.push([bodies[first].id, bodies[second].id]);
            }
        }
    }
    contacts
}

/// The radius of the personal space of a walker of `radius`, 5/4 of it.
fn space(radius: Num) -> Num {
    Num::from_bits(radius.to_bits() * 5 / 4)
}

/// The contacts the broadphase finds among `bodies`, its walkers among the colliders and the
/// others in the static index, by the stable ids of the two.
fn found(broadphase: &mut Broadphase, bodies: &[SceneUnit]) -> Vec<[StableId; 2]> {
    let walkers = walkers(bodies);
    let index = statics(bodies);
    let contacts = broadphase.contacts(&walkers, &index);
    contacts
        .iter()
        .map(|contact| [contact.first, contact.second])
        .collect()
}

#[test]
fn the_cells_find_every_near_pair_a_check_of_every_pair_finds() {
    let mut broadphase = Broadphase::default();
    // Crowded, sparse, and spread across cells on both sides of the origin, from several
    // seeds, each with the buffers the scene before left; the last two over two and three
    // layers, where bodies of other layers that overlap on the ground plane have no contact.
    let mut crowded = 0;
    // Two crowded scenes hold boxes for the bodies that may not be pushed.
    for (seed, count, span, layers, boxes) in [
        (1, 300, 8, 1, false),
        (2, 300, 8, 1, false),
        (3, 500, 40, 1, false),
        (4, 60, 3, 1, false),
        (5, 2, 1, 1, false),
        (8, 300, 8, 2, false),
        (9, 300, 8, 3, false),
        (10, 300, 8, 1, true),
        (11, 300, 8, 2, true),
    ] {
        let colliders = scene(seed, count, span, layers, boxes);
        let expected = every_pair(&colliders);
        let mut flat = colliders.clone();
        for collider in &mut flat {
            collider.layer = Layer::FIRST;
        }
        let across = every_pair(&flat).len() - expected.len();
        assert_eq!(across > 0, layers > 1, "{across} contacts across layers");
        assert_eq!(found(&mut broadphase, &colliders), expected, "seed {seed}");
        crowded = crowded.max(expected.len());
    }
    assert!(
        crowded > 100,
        "{crowded} contacts in the most crowded scene"
    );
    assert_eq!(found(&mut broadphase, &[]), Vec::<[StableId; 2]>::new());

    // Walkers of 0.35 m to 2,048 m mixed, over two layers, from a base of twice the narrowest
    // space, 5/4 of 0.35 m, 0.875 m: each size takes its own level, twice its space over the
    // base rounded up to a power of two, the same as twice its radius over 0.7 m, 0.8 m
    // 2.3 to 4, level 2, 3 m 8.6 to 16, level 4, 17 m 48.6 to 64, level 6, 120 m 343 to 512,
    // level 9, and 2,048 m 5,851 to 8,192, level 13; and the pairs within a level and across
    // levels are a check of every pair's.
    let sizes = [35, 80, 300, 1_700, 12_000, 204_800].map(|cm| Num::int(cm) / 100);
    for seed in [12, 13] {
        let mut colliders = scene(seed, 300, 60, 2, true);
        let movable = colliders.iter_mut().filter(|collider| collider.movable);
        for (at, collider) in movable.enumerate() {
            let size = match at % 50 {
                0 => 5,
                1 | 2 => 4,
                3..=6 => 3,
                7..=14 => 2,
                _ => at % 2,
            };
            collider.shape = Shape::Circle(Radius::new(sizes[size]).unwrap());
        }
        assert_eq!(
            found(&mut broadphase, &colliders),
            every_pair(&colliders),
            "seed {seed}"
        );
        let walkers = walkers(&colliders);
        let levels = Broadphase::levels(&walkers).unwrap();
        assert_eq!(levels, CellLevels::new(space(sizes[0]) * 2));
        assert_eq!(
            sizes.map(|size| levels.level(space(size))),
            [0, 2, 4, 6, 9, 13]
        );
        let mut held: Vec<u8> = broadphase
            .cells
            .iter()
            .map(|cell| cell.key.level())
            .collect();
        held.sort_unstable();
        held.dedup();
        assert_eq!(held, [0, 2, 4, 6, 9, 13]);
    }

    // Walkers of 0.35 m over 160 m square, the first body a static one of 64 m at the origin,
    // which about half of them come near: the cells stay twice a walker's space wide.
    let walker = Num::from_bits((35 << Num::FRAC_BITS) / 100);
    for seed in [6, 7] {
        let mut colliders = scene(seed, 400, 80, 1, false);
        for collider in colliders.iter_mut().filter(|collider| collider.movable) {
            collider.shape = Shape::Circle(Radius::new(walker).unwrap());
        }
        colliders[0].point = Vec3::ZERO;
        colliders[0].shape = Shape::Circle(Radius::new(Num::int(64)).unwrap());
        colliders[0].movable = false;
        colliders[0].walking = false;
        let expected = every_pair(&colliders);
        let wide = expected
            .iter()
            .filter(|contact| contact[0] == colliders[0].id)
            .count();
        assert!(wide > 100, "{wide} walkers overlap the wide body");
        assert_eq!(found(&mut broadphase, &colliders), expected, "seed {seed}");
        let walkers = walkers(&colliders);
        assert_eq!(
            Broadphase::levels(&walkers),
            Some(CellLevels::new(space(walker) * 2))
        );
    }
}
