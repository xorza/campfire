use super::*;

const KINDS: [SlotKind; 3] = [SlotKind::new(0), SlotKind::new(1), SlotKind::new(2)];

/// `count` slots of the first kind, each of action 0, not learned.
fn slots(count: usize) -> ActionSlots {
    ActionSlots::new((0..count).map(|_| (ActionId::new(0), KINDS[0], None)))
}

#[test]
fn a_kind_starts_at_its_first_slot_and_a_kind_with_no_slot_starts_nowhere() {
    // A full unit of one kind: the kind after it has no slot, where its slots would begin is
    // past every index.
    let full = slots(ActionSlots::LIMIT);
    assert_eq!(full.first_of(KINDS[0]), Some(0));
    assert_eq!(full.first_of(KINDS[1]), None);
    assert_eq!(slots(0).first_of(KINDS[0]), None);
    // Two slots of the first kind and two of the last: the kind between them has none.
    let apart = slots(2).with_empty(KINDS[2], 2);
    assert_eq!(apart.first_of(KINDS[1]), None);
    assert_eq!(apart.first_of(KINDS[2]), Some(2));
}

#[test]
fn a_unit_holds_as_many_slots_as_a_slot_index_counts() {
    let grown = slots(255).with_granted(KINDS[1], &[ActionId::new(1)], None);
    assert_eq!(grown.len(), 256);
    assert_eq!(grown.indexed().count(), 256);
    assert_eq!(grown.indexed().last().map(|(at, _)| at), Some(255));
    assert_eq!(grown.first_of(KINDS[1]), Some(255));
    assert_eq!(slots(1).with_empty(KINDS[0], 255).len(), 256);
}

#[test]
#[should_panic(expected = "a unit holds at most 256 slots")]
fn a_grant_onto_a_full_unit_panics() {
    let _ = slots(256).with_granted(KINDS[1], &[ActionId::new(1)], None);
}

#[test]
#[should_panic(expected = "a unit holds at most 256 slots")]
fn empty_slots_past_the_limit_panic() {
    let _ = slots(2).with_empty(KINDS[0], 255);
}

#[test]
#[should_panic(expected = "a unit holds at most 256 slots")]
fn new_slots_past_the_limit_panic() {
    let _ = slots(257);
}
