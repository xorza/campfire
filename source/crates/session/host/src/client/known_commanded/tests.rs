use campfire_codec::Binary;

use super::*;

fn ids(values: &[u8]) -> Vec<StableId> {
    values
        .iter()
        .map(|&value| Binary::decode(&[value]).unwrap())
        .collect()
}

#[test]
fn the_client_knows_the_units_of_the_last_whole_select_the_server_applied() {
    let (a, b) = (ids(&[1, 2]), ids(&[3]));
    let mut known = KnownCommanded::default();
    // At the start it knows nothing; a select of `a` in seq 4 waits for its ack.
    assert!(!known.commands(&a));
    known.sent(InputSeq::new(4), &a);
    assert!(!known.commands(&a));
    // The server applied 4: `a` alone needs no select.
    known.acknowledge(InputSeq::new(4), 1);
    assert!(known.commands(&a) && !known.commands(&b));
    // A select of `b` in seq 6 whose packet the server refused changes nothing once an ack of
    // the seq after it passes it, as the server answers in order; while it waits, no order goes
    // without a select.
    known.sent(InputSeq::new(6), &b);
    assert!(!known.commands(&a));
    known.acknowledge(InputSeq::new(7), 1);
    assert!(known.commands(&a) && !known.commands(&b));
    // A part of a select past one payload, applied, leaves the client not knowing, and an ack
    // of a seq it never sent passes it over.
    known.sent_part(InputSeq::new(8));
    known.sent_part(InputSeq::new(9));
    known.acknowledge(InputSeq::new(8), 3);
    assert!(!known.commands(&a) && !known.commands(&b));
    known.sent(InputSeq::new(11), &b);
    known.acknowledge(InputSeq::new(11), 1);
    assert!(known.commands(&b));
    // A failed link forgets it all.
    known.clear();
    assert!(!known.commands(&b));
}

#[test]
fn a_client_that_always_has_a_select_in_flight_holds_only_the_waiting_ones() {
    // 100 selects of 2 units, each acknowledged once the next is sent: the buffer holds the
    // units of the one select that waits, never those of the selects answered.
    let units = ids(&[1, 2]);
    let mut known = KnownCommanded::default();
    known.sent(InputSeq::new(0), &units);
    for seq in 1..100 {
        known.sent(InputSeq::new(seq), &units);
        known.acknowledge(InputSeq::new(seq - 1), 1);
        assert_eq!(known.waiting.units.len(), 2);
    }
    known.acknowledge(InputSeq::new(99), 1);
    assert!(known.commands(&units));
    assert!(known.waiting.units.is_empty());
}
