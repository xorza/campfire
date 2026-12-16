use campfire_codec::Toml;
use campfire_common::{SegmentSeed, Tick};
use campfire_math::RngStream;

use super::*;

#[derive(Debug, Deserialize)]
struct Data {
    range: WanderRange,
}

#[test]
fn a_range_reads_its_ends_in_order_and_refuses_them_inverted() {
    let read = |text: &str| Toml::parse::<Data>(text).map(|data| data.range);
    assert_eq!(
        read("range = [5, 50]").unwrap(),
        WanderRange { low: 5, high: 50 }
    );
    assert_eq!(
        read("range = [-3, -3]").unwrap(),
        WanderRange { low: -3, high: -3 }
    );
    assert!(read("range = [50, 5]").is_err());
}

/// A draw is the low end plus a twin's `below` of the span: 5 to 50 is 5 plus a draw below 46,
/// and −3 to −3 is −3, which still takes its word, so a later draw follows the twin's.
#[test]
fn a_draw_is_its_low_end_plus_a_draw_below_its_span() {
    let rng = || {
        let seed = SegmentSeed::new(*b"campfire wander test seed 32 byt");
        Rng::new(&seed, RngStream::new("test.wander"), 7, Tick::ZERO)
    };
    let (mut drawn, mut twin) = (rng(), rng());
    let below = |twin: &mut Rng, span| twin.below(NonZeroU64::new(span).unwrap());
    let wide = WanderRange::new(5, 50).unwrap();
    let point = WanderRange::new(-3, -3).unwrap();
    for _ in 0..8 {
        let expected = 5 + i64::try_from(below(&mut twin, 46)).unwrap();
        assert_eq!(wide.draw(&mut drawn), Num::int(expected));
        assert_eq!(below(&mut twin, 1), 0);
        assert_eq!(point.draw(&mut drawn), Num::int(-3));
    }
}
