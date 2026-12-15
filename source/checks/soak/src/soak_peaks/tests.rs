use super::*;

const fn peaks(heap_bytes: u64, entities: u32, archetypes: usize) -> SoakPeaks {
    SoakPeaks {
        heap_bytes,
        entities,
        archetypes,
    }
}

#[test]
fn a_half_keeps_each_count_at_its_peak() {
    let mut half = SoakPeaks::default();
    half.record(peaks(100, 5, 3));
    half.record(peaks(90, 7, 2));
    half.record(peaks(95, 6, 4));
    assert_eq!(half, peaks(100, 7, 4));
}

#[test]
fn a_count_past_its_first_peak_fails_and_one_at_it_does_not() {
    let first = peaks(1000, 50, 20);
    // Each at the first half's peak, or below it, passes.
    assert_eq!(SoakFailure::of(first, first), []);
    assert_eq!(SoakFailure::of(first, peaks(999, 49, 19)), []);
    // One byte, one entity and one archetype past it each fail, by its own case.
    assert_eq!(
        SoakFailure::of(first, peaks(1001, 51, 21)),
        [
            SoakFailure::Heap {
                first: 1000,
                second: 1001,
                margin: SoakFailure::HEAP_MARGIN_BYTES,
            },
            SoakFailure::Entities {
                first: 50,
                second: 51
            },
            SoakFailure::Archetypes {
                first: 20,
                second: 21
            },
        ]
    );
    assert_eq!(
        SoakFailure::of(first, peaks(1000, 50, 21)),
        [SoakFailure::Archetypes {
            first: 20,
            second: 21
        }]
    );
}
