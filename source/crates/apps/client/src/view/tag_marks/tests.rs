use std::time::Duration;

use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::world::World;

use super::*;

/// Two marks: of tag 3, over 1 s, stilling clips; of tag 5, over no time.
fn marks() -> TagMarks {
    TagMarks(vec![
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
    ])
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
fn a_mark_stills_a_unit_of_its_tag_only_when_it_says_so() {
    let marks = marks();
    assert!(marks.stills(TagSet::from([Tag::new(3)])));
    assert!(!marks.stills(TagSet::from([Tag::new(5)])));
    assert!(!marks.stills(TagSet::default()));
    assert!(marks.holds(TagSet::from([Tag::new(5)])));
    assert!(!marks.holds(TagSet::from([Tag::new(4)])));
    // A mark of a tag the match lacks marks nothing.
    let lacked = TagMarks(vec![ResolvedMark {
        tag: None,
        fade_seconds: 1.0,
        blink_seconds: None,
        stills: true,
    }]);
    assert!(!lacked.stills(TagSet::from([Tag::new(3)])));
    assert_eq!(
        lacked.step(&mut [0.0], TagSet::from([Tag::new(3)]), 1.0),
        None
    );
}

/// The frame's fade over `world` after `ms` more milliseconds: the roots listed, and their fades.
fn faded(world: &mut World, ms: u64) -> (Vec<Entity>, Vec<f32>) {
    let mut time = world.resource_mut::<Time<ViewClock>>();
    time.advance_by(Duration::from_millis(ms));
    world.run_system_cached(TagMarksPlugin::fade).unwrap();
    let fading = world.resource::<FadingMarks>();
    (fading.roots.clone(), fading.fades.clone())
}

#[test]
fn a_frames_fade_lists_the_units_that_take_a_marked_tag_until_each_mark_faded_out() {
    let mut world = World::new();
    world.insert_resource(marks());
    world.init_resource::<FadingMarks>();
    world.init_resource::<Time<ViewClock>>();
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
