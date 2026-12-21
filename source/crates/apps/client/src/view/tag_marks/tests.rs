use std::time::Duration;

use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::world::World;
use campfire_interaction::Rider;
use campfire_sim::IdAllocator;

use super::*;
use crate::selection::Selection;

/// Two marks: of tag 3, over 1 s, stilling clips; of tag 5, over no time.
fn marks() -> TagMarks {
    TagMarks {
        marks: vec![
            ResolvedMark {
                tag: Some(Tag::new(3)),
                fade_seconds: 1.0,
                blink_seconds: None,
                stills: true,
            },
            ResolvedMark {
                tag: Some(Tag::new(5)),
                fade_seconds: 0.0,
                blink_seconds: None,
                stills: false,
            },
        ],
        flash: None,
    }
}

#[test]
fn a_mark_fades_in_while_its_tag_is_held_and_out_after_and_tints_by_its_step() {
    let marks = marks();
    let (first, second) = (TagSet::from([Tag::new(3)]), TagSet::from([Tag::new(5)]));
    let mut fades = [0.0; 2];
    // 0.1 s of 1 s held: 0.1 of the fade, 3 of 30 steps, the third from 0 at 2.
    let tint = marks.step(&mut fades, first, 0.1);
    assert_eq!(tint, Some(Tint::Mark { mark: 0, step: 2 }));
    // 0.25 s more: 0.35, 10.5 steps rounded up to 11, at 10.
    let tint = marks.step(&mut fades, first, 0.25);
    assert!((fades[0] - 0.35).abs() < 1e-6, "{fades:?}");
    assert_eq!(tint, Some(Tint::Mark { mark: 0, step: 10 }));
    // 2 s more: whole, the last step, 29.
    assert_eq!(
        marks.step(&mut fades, first, 2.0),
        Some(Tint::Mark { mark: 0, step: 29 })
    );
    // The tag of the second, which fades at once, while the first fades out: the first still
    // shows, 0.5 s out of 1, at 15 steps, 14; the second waits behind it.
    let tint = marks.step(&mut fades, second, 0.5);
    assert_eq!(fades, [0.5, 1.0]);
    assert_eq!(tint, Some(Tint::Mark { mark: 0, step: 14 }));
    // Once the first is out, the second shows whole; and it goes at once with its tag.
    assert_eq!(
        marks.step(&mut fades, second, 0.5),
        Some(Tint::Mark { mark: 1, step: 29 })
    );
    assert_eq!(marks.step(&mut fades, TagSet::default(), 0.01), None);
    assert_eq!(fades, [0.0, 0.0]);
}

#[test]
fn a_blinking_mark_comes_whole_each_span_and_fades_out_each_time() {
    // Whole each 0.5 s, faded out over 0.125 s.
    let mark = ResolvedMark {
        tag: Some(Tag::new(3)),
        fade_seconds: 0.125,
        blink_seconds: Some(0.5),
        stills: false,
    };
    let mut fade = 0.0;
    let mut shown = |held, seconds| mark.advance(&mut fade, held, seconds);
    // Whole in the frame the unit takes the tag, half 1/16 s on, gone at 1/8 and at 7/16, whole
    // again at 1/2.
    assert_eq!(shown(true, 0.25), 1.0);
    assert_eq!(shown(true, 0.0625), 0.5);
    assert_eq!(shown(true, 0.0625), 0.0);
    assert_eq!(shown(true, 0.3125), 0.0);
    assert_eq!(shown(true, 0.0625), 1.0);
    // A frame of 1 1/16 s passes two more and stands 1/16 s into the third.
    assert_eq!(shown(true, 1.0625), 0.5);
    // The tag gone, the blink fades out, and none comes after it.
    assert_eq!(shown(false, 0.03125), 0.25);
    assert_eq!(shown(false, 0.03125), 0.0);
    assert_eq!(shown(false, 0.5), 0.0);
    assert_eq!(fade, 0.0);
}

#[test]
fn a_flash_comes_whole_and_fades_out_over_its_own_time_showing_over_every_mark() {
    // The marks, and a flash of 0.5 s: each eighth of a second takes a quarter of it.
    let flashing = TagMarks {
        flash: Some(0.5),
        ..marks()
    };
    let held = TagSet::from([Tag::new(3)]);
    // A unit that holds the first mark's tag flashes: the flash, the third tint, shows whole at
    // its last step, 29, over the mark, an eighth in.
    let mut fades = [0.0, 0.0, 1.0];
    let flash = |step| Some(Tint::Mark { mark: 2, step });
    assert_eq!(flashing.step(&mut fades, held, 0.125), flash(29));
    assert_eq!(fades, [0.125, 0.0, 0.75]);
    // Three quarters left: 22.5 of 30 steps rounded up to 23, at 22; a half, 15, at 14; a
    // quarter, 7.5 up to 8, at 7.
    assert_eq!(flashing.step(&mut fades, held, 0.125), flash(22));
    assert_eq!(flashing.step(&mut fades, held, 0.125), flash(14));
    assert_eq!(flashing.step(&mut fades, held, 0.125), flash(7));
    // Gone, the mark shows again, at 0.625 of its second: 18.75 steps up to 19, at 18.
    assert_eq!(
        flashing.step(&mut fades, held, 0.125),
        Some(Tint::Mark { mark: 0, step: 18 })
    );
    assert_eq!(fades, [0.625, 0.0, 0.0]);
    // A flash of no time shows its whole for the frame it comes in alone, of a unit of no tag.
    let instant = TagMarks {
        flash: Some(0.0),
        ..marks()
    };
    let mut fades = [0.0, 0.0, 1.0];
    assert_eq!(instant.step(&mut fades, TagSet::NONE, 0.125), flash(29));
    assert_eq!(instant.step(&mut fades, TagSet::NONE, 0.125), None);
}

#[test]
fn a_mark_stills_a_unit_of_its_tag_only_when_it_says_so() {
    let marks = marks();
    assert!(marks.stills(TagSet::from([Tag::new(3)])));
    assert!(!marks.stills(TagSet::from([Tag::new(5)])));
    assert!(!marks.stills(TagSet::default()));
    assert!(marks.holds(TagSet::from([Tag::new(5)])));
    assert!(!marks.holds(TagSet::from([Tag::new(4)])));
    // A mark of a tag the match lacks marks nothing.
    let lacked = TagMarks {
        marks: vec![ResolvedMark {
            tag: None,
            fade_seconds: 1.0,
            blink_seconds: None,
            stills: true,
        }],
        flash: None,
    };
    assert!(!lacked.stills(TagSet::from([Tag::new(3)])));
    assert_eq!(
        lacked.step(&mut [0.0], TagSet::from([Tag::new(3)]), 1.0),
        None
    );
}

#[test]
fn a_frames_new_roots_join_the_list_sorted_once_each_and_a_listed_one_flashes_in_place() {
    // Roots 1 to 6, of 2 fades each, the flash's the last; 2 and 5 listed, of fades 0.5 and 0.25.
    // The frame lists 6, 1 and 3, then 1 again flashing, 5 flashing and 4 twice, once flashing:
    // 1, 3, 4 and 6 join, sorted, faded out, 1 and 4 flashing whole; 5 flashes in place.
    // The list holds its roots sorted, whatever order that is; the fades are written here by
    // root, and laid in the list's order.
    let root = |at| Entity::from_raw_u32(at).unwrap();
    let laid = |fades: [[f32; 2]; 6]| {
        let mut by_root: Vec<(Entity, [f32; 2])> = (1..=6).map(root).zip(fades).collect();
        by_root.sort_by_key(|&(root, _)| root);
        let roots: Vec<Entity> = by_root.iter().map(|&(root, _)| root).collect();
        (
            roots,
            by_root
                .into_iter()
                .flat_map(|(_, fades)| fades)
                .collect::<Vec<f32>>(),
        )
    };
    let mut held = [(root(2), [0.5, 0.0]), (root(5), [0.25, 0.0])];
    held.sort_by_key(|&(root, _)| root);
    let mut fading = FadingMarks {
        roots: held.map(|(root, _)| root).to_vec(),
        fades: held.iter().flat_map(|&(_, fades)| fades).collect(),
        joining: Vec::new(),
    };
    for (at, flashes) in [
        (6, false),
        (1, false),
        (3, false),
        (1, true),
        (5, true),
        (4, false),
        (4, true),
    ] {
        fading.joining.push((root(at), flashes));
    }
    fading.join(2);
    let fades = [
        [0.0, 1.0],
        [0.5, 0.0],
        [0.0, 0.0],
        [0.0, 1.0],
        [0.25, 1.0],
        [0.0, 0.0],
    ];
    assert_eq!((fading.roots.clone(), fading.fades.clone()), laid(fades));
    assert_eq!(fading.joining, []);
    // A frame that lists only roots listed changes nothing but their flashes.
    fading.joining.extend([(root(6), false), (root(2), true)]);
    fading.join(2);
    let fades = [
        [0.0, 1.0],
        [0.5, 1.0],
        [0.0, 0.0],
        [0.0, 1.0],
        [0.25, 1.0],
        [0.0, 0.0],
    ];
    assert_eq!((fading.roots.clone(), fading.fades.clone()), laid(fades));
}

/// The frame's fade over `world` after `ms` more milliseconds: the roots listed, which the list
/// holds sorted, and their fades, each root's after the last's, here in the order the roots were
/// spawned.
fn faded(world: &mut World, ms: u64) -> (Vec<Entity>, Vec<f32>) {
    let mut time = world.resource_mut::<Time<ViewClock>>();
    time.advance_by(Duration::from_millis(ms));
    world.run_system_cached(TagMarksPlugin::fade).unwrap();
    let fading = world.resource::<FadingMarks>();
    assert!(fading.roots.is_sorted());
    let slots = world.resource::<TagMarks>().slots();
    let mut listed: Vec<_> = (fading.roots.iter().copied())
        .zip(fading.fades.chunks(slots))
        .collect();
    listed.sort_by_key(|&(root, _)| root.index());
    let roots = listed.iter().map(|&(root, _)| root).collect();
    (
        roots,
        listed
            .into_iter()
            .flat_map(|(_, fades)| fades.to_vec())
            .collect(),
    )
}

#[test]
fn a_frames_fade_lists_the_units_that_take_a_marked_tag_until_each_mark_faded_out() {
    let mut world = World::new();
    world.insert_resource(marks());
    world.init_resource::<FadingMarks>();
    world.init_resource::<Time<ViewClock>>();
    world.init_resource::<EntityIndex>();
    // Three drawn units, each of one model.
    let units = [(); 3].map(|()| world.spawn(UnitTags::default()).id());
    let roots = units.map(|unit| world.spawn(DrawingOf(unit)).id());
    let models = roots.map(|root| world.spawn((Paint::default(), ChildOf(root))).id());
    let tag = |world: &mut World, unit: Entity, tags: &[u16]| {
        let tags = tags.iter().map(|&tag| Tag::new(tag)).collect();
        world.get_mut::<UnitTags>(unit).unwrap().tags = tags;
    };
    let tint = |world: &World, model| world.get::<Paint>(model).unwrap().tint;
    let tints = |world: &World| models.map(|model| tint(world, model));
    let mark = |mark, step| Some(Tint::Mark { mark, step });
    // None holds a marked tag, nor one the marks lack: none is listed.
    tag(&mut world, units[2], &[4]);
    assert_eq!(faded(&mut world, 250), (vec![], vec![]));
    // The second takes the first mark's tag: its root alone is listed, a quarter of a second
    // into its fade of 1 s, 7.5 of 30 steps rounded up to 8, at 7; its model alone is tinted.
    tag(&mut world, units[1], &[3]);
    assert_eq!(faded(&mut world, 250), (vec![roots[1]], vec![0.25, 0.0]));
    assert_eq!(tints(&world), [None, mark(0, 7), None]);
    // Its tag gone, it fades out over the mark's time, listed while it does: an eighth of a
    // second leaves an eighth, 3.75 steps rounded up to 4, at 3; another, none, and it goes.
    tag(&mut world, units[1], &[]);
    assert_eq!(faded(&mut world, 125), (vec![roots[1]], vec![0.125, 0.0]));
    assert_eq!(tints(&world), [None, mark(0, 3), None]);
    assert_eq!(faded(&mut world, 125), (vec![], vec![]));
    assert_eq!(tints(&world), [None; 3]);
    // The first takes the tag, then the third a quarter of a second after; the third's tags
    // change again while it is listed, which lists it once, its second mark whole at once.
    tag(&mut world, units[0], &[3]);
    assert_eq!(faded(&mut world, 250), (vec![roots[0]], vec![0.25, 0.0]));
    tag(&mut world, units[2], &[3]);
    let both = (vec![roots[0], roots[2]], vec![0.5, 0.0, 0.25, 0.0]);
    assert_eq!(faded(&mut world, 250), both);
    tag(&mut world, units[2], &[3, 5]);
    let both = (vec![roots[0], roots[2]], vec![0.75, 0.0, 0.5, 1.0]);
    assert_eq!(faded(&mut world, 250), both);
    // The first's drawing goes while it fades: the third's root and fades take its place, and
    // fade on.
    world.entity_mut(roots[0]).despawn();
    assert_eq!(faded(&mut world, 250), (vec![roots[2]], vec![0.75, 1.0]));
    assert_eq!(tint(&world, models[2]), mark(0, 22));
    // A unit drawn holding a marked tag is listed as it is drawn, its drawing of no model yet
    // tinting none.
    let late = world.spawn(UnitTags::default()).id();
    tag(&mut world, late, &[5]);
    assert_eq!(faded(&mut world, 0).0, [roots[2]]);
    let late_root = world.spawn(DrawingOf(late)).id();
    let listed = (vec![roots[2], late_root], vec![0.75, 1.0, 0.0, 1.0]);
    assert_eq!(faded(&mut world, 0), listed);
}

#[test]
fn a_unit_flashes_as_the_player_selects_it_with_its_riders_and_none_held_selected() {
    let mut world = World::new();
    world.insert_resource(TagMarks {
        flash: Some(0.5),
        ..marks()
    });
    world.init_resource::<FadingMarks>();
    world.init_resource::<Time<ViewClock>>();
    world.init_resource::<EntityIndex>();
    world.init_resource::<Selection>();
    world.init_resource::<MarkedUnits>();
    // Three drawn units, each of one model: a container, its rider, and one apart.
    let mut allocator = IdAllocator::default();
    let ids = [(); 3].map(|()| allocator.allocate());
    let units = ids.map(|id| world.spawn((id, UnitTags::default())).id());
    let rider = Rider {
        id: ids[1],
        room: 1,
        leaves: true,
        point: None,
    };
    let riders = Riders::unchecked([rider], None);
    world.entity_mut(units[0]).insert(riders);
    let roots = units.map(|unit| world.spawn(DrawingOf(unit)).id());
    let models = roots.map(|root| world.spawn((Paint::default(), ChildOf(root))).id());
    let tints = |world: &World| models.map(|model| world.get::<Paint>(model).unwrap().tint);
    let select = |world: &mut World, units: &[StableId], ms| {
        world.resource_mut::<Selection>().pick(units, |_| None);
        world.run_system_cached(MarkedUnits::mark_selected).unwrap();
        faded(world, ms)
    };
    let mark = |mark, step| Some(Tint::Mark { mark, step });
    // None selected: none flashes.
    assert_eq!(select(&mut world, &[], 125), (vec![], vec![]));
    // The container selected: it and its rider flash, an eighth of a second into the flash of
    // half of one, a quarter gone; the unit apart does not.
    let flashed = (
        vec![roots[0], roots[1]],
        vec![0.0, 0.0, 0.75, 0.0, 0.0, 0.75],
    );
    assert_eq!(select(&mut world, &[ids[0]], 125), flashed);
    assert_eq!(tints(&world), [mark(2, 29), mark(2, 29), None]);
    // The unit apart joins the selection holding the first mark's tag: it flashes over its mark
    // as the two held selected fade on, flashed no more.
    world.get_mut::<UnitTags>(units[2]).unwrap().tags = TagSet::from([Tag::new(3)]);
    let both = [ids[0], ids[2]];
    let joined = select(&mut world, &both, 125);
    assert_eq!(joined.0, [roots[0], roots[1], roots[2]]);
    assert_eq!(tints(&world), [mark(2, 22), mark(2, 22), mark(2, 29)]);
    // Two more eighths show the first two flashes at a half and a quarter, the last of them; a
    // third finds them gone, and takes their roots off, as they hold no marked tag, while the
    // third flash shows at its quarter.
    select(&mut world, &both, 125);
    select(&mut world, &both, 125);
    assert_eq!(tints(&world), [mark(2, 7), mark(2, 7), mark(2, 14)]);
    assert_eq!(select(&mut world, &both, 125).0, [roots[2]]);
    assert_eq!(tints(&world), [None, None, mark(2, 7)]);
    // The rider alone selected: it flashes again, as it was not selected before; the third's
    // flash gone, its mark shows, five eighths into its second: 18.75 steps up to 19, at 18.
    let alone = select(&mut world, &[ids[1]], 125);
    assert_eq!(alone.0, [roots[1], roots[2]]);
    assert_eq!(tints(&world), [None, mark(2, 29), mark(0, 18)]);
}
