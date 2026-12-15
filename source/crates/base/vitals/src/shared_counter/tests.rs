use crate::{Counter, SampleWindow};

use super::*;

#[test]
fn a_reader_takes_its_windows_through_a_counter() {
    let shared = SharedCounter::new();
    let mut reader = Counter::default();
    shared.add(5);
    shared.add(2);
    reader.advance_to(shared.total());
    assert_eq!(reader.take(SampleWindow::Second), 7);
    shared.add(1);
    reader.advance_to(shared.total());
    assert_eq!(reader.take(SampleWindow::Second), 1);
}
