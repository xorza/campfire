use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::query::{With, Without};

use super::*;

/// An archetype is in the set once inserted, across a word boundary, and no other is.
#[test]
fn a_set_holds_exactly_what_it_inserted() {
    let mut set = ArchetypeSet::default();
    for index in [0, 63, 64, 130] {
        set.insert(ArchetypeId::new(index));
    }
    let members: Vec<usize> = (0..200)
        .filter(|&index| set.contains(ArchetypeId::new(index)))
        .collect();
    assert_eq!(members, [0, 63, 64, 130]);
    // Index 130 is bit 2 of word 2, so the set holds three words.
    assert_eq!(set.words.len(), 3);
}

#[derive(Component)]
struct Marked;

#[derive(Component)]
struct Other;

/// A rule's filter matches the archetypes its type does, here those with `Marked` and
/// without `Other`; a rule's sets hold what each index took, and nothing for an index that
/// took none; and the new archetypes are those made since the last take, each once.
#[test]
fn a_rules_filter_sets_and_new_archetypes_follow_the_world() {
    let mut world = World::new();
    let filter = RuleFilter::of::<(With<Marked>, Without<Other>)>(&mut world);
    let mut new = NewArchetypes::default();
    // A new world holds archetypes of its own, the empty one among them.
    assert!(!new.take(world.archetypes()).is_empty());
    let marked = world.spawn(Marked).id();
    let both = world.spawn((Marked, Other)).id();
    let bare = world.spawn_empty().id();
    let archetype = |world: &World, entity: Entity| world.entity(entity).archetype().id();
    let made: Vec<_> = new
        .take(world.archetypes())
        .iter()
        .map(Archetype::id)
        .collect();
    // The bare entity is of the empty archetype, which was there: the two others are new.
    assert_eq!(made, [archetype(&world, marked), archetype(&world, both)]);
    assert_eq!(new.take(world.archetypes()).len(), 0);
    let matched = [marked, both, bare].map(|entity| {
        let entity = world.entity(entity);
        filter.matches(world.components(), entity.archetype())
    });
    assert_eq!(matched, [true, false, false]);

    let mut sets = RuleSets::default();
    sets.insert(2, archetype(&world, marked));
    let holds = |sets: &RuleSets, rule| {
        [marked, both].map(|entity| sets.of(rule).contains(archetype(&world, entity)))
    };
    assert_eq!(holds(&sets, 2), [true, false]);
    assert_eq!(holds(&sets, 0), [false, false]);
    assert_eq!(holds(&sets, 7), [false, false]);
}
