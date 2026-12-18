use std::num::NonZeroU32;

use campfire_common::SegmentSeed;
use campfire_common::Tick;
use campfire_math::RngStream;

use super::*;

/// A way of the kinds `deaths`, of `weight` and `overkill_percent`, that keeps its unit `keep_ms`
/// and up to `spread_ms` more.
fn way(
    deaths: Bits256,
    weight: u32,
    overkill_percent: i64,
    [keep_ms, spread_ms]: [u32; 2],
) -> DeathWay {
    DeathWay {
        deaths,
        when: None,
        weight,
        overkill_percent: Num::int(overkill_percent),
        keep_ms,
        spread_ms,
    }
}

/// A death of the kind at `kind`, of no tags, of `overkill`.
fn fell(kind: usize, overkill: Num) -> FellBy {
    FellBy {
        kind: DeathKind::at(kind),
        tags: TagSet::NONE,
        overkill,
    }
}

#[test]
fn a_ways_weight_is_its_own_and_its_overkills_toward_zero_and_none_for_a_death_it_does_not_take() {
    let crushed = Bits256::NONE.with(1);
    // 10 and 20 % of the overkill in whole most lives: at 34, 6.8, 6 more; at exactly 5, 1; at
    // 4.9, 0.98, none.
    let bold = way(crushed, 10, 20, [0, 0]);
    let tenths = |tenths: i64| Num::int(tenths) / Num::int(10);
    assert_eq!(bold.weight(fell(1, Num::int(34))), 16);
    assert_eq!(bold.weight(fell(1, Num::int(5))), 11);
    assert_eq!(bold.weight(fell(1, tenths(49))), 10);
    // A death of another kind: none.
    assert_eq!(bold.weight(fell(0, Num::int(34))), 0);
    // −30 %: at 10, −3, 7; at 100, −30, 1 at the least; at 0.5, −0.15, none.
    let meek = way(crushed, 10, -30, [0, 0]);
    let at = |overkill| meek.weight(fell(1, overkill));
    assert_eq!(
        [at(Num::int(10)), at(Num::int(100)), at(tenths(5))],
        [7, 1, 10]
    );
}

#[test]
fn a_roll_falls_in_the_first_way_whose_weight_holds_it_past_those_that_do_not_take_its_death() {
    // Weights 10, none of a crush, and 5: rolls 0 to 9 the first, 10 to 14 the third.
    let ways = [
        way(Bits256::ALL, 10, 0, [0, 0]),
        way(Bits256::NONE.with(2), 3, 0, [0, 0]),
        way(Bits256::ALL, 5, 0, [0, 0]),
    ];
    let at = |roll| OnDeath::way_at(&ways, fell(1, Num::ZERO), roll);
    assert_eq!([0, 9, 10, 14].map(at), [0, 0, 2, 2]);
    // Of a crush, the second takes rolls 10 to 12 and the third 13 to 17.
    let crush = |roll| OnDeath::way_at(&ways, fell(2, Num::ZERO), roll);
    assert_eq!([9, 10, 12, 13, 17].map(crush), [0, 1, 1, 2, 2]);
}

#[test]
fn a_death_takes_a_way_kept_its_time_and_a_draw_of_its_spread_or_despawns_or_stays() {
    let rate = MatchRate::new(NonZeroU32::new(30).unwrap());
    let draws = || {
        Rng::new(
            &SegmentSeed::ZERO,
            RngStream::new("test.death"),
            1,
            Tick::ZERO,
        )
    };
    // One way of crushes alone, kept 1000 ms, 30 ticks at 30 a second, and none more.
    let one = OnDeath::Ways(Box::new([way(Bits256::NONE.with(1), 1, 0, [1000, 0])]));
    let taken = one.take(fell(1, Num::ZERO), rate, draws);
    let kept = |ticks| Some(Ticks::new(ticks));
    // Its middle a draw of 35 % to 65 % of 30 ticks, 10 to 19, after the way's and the spread's.
    let mut rng = draws();
    let [_, _] = [rng.below(NonZeroU64::MIN), rng.below(NonZeroU64::MIN)];
    let middle = 10 + rng.below(NonZeroU64::new(10).unwrap());
    let drawn = WayDrawn {
        id: DeathWayId::new(0),
        middle: Ticks::new(middle),
    };
    assert_eq!(
        taken,
        DeathTaken {
            way: Some(drawn),
            kept: kept(30)
        }
    );
    // A death of another kind no way takes despawns as the least keep, and draws nothing.
    let despawned = DeathTaken {
        way: None,
        kept: Some(SimTick::FRAME_MOST),
    };
    assert_eq!(
        one.take(fell(0, Num::ZERO), rate, || unreachable!()),
        despawned
    );
    assert_eq!(
        OnDeath::Despawn.take(fell(0, Num::ZERO), rate, || unreachable!()),
        despawned
    );
    let stays = DeathTaken {
        way: None,
        kept: None,
    };
    assert_eq!(
        OnDeath::Stay.take(fell(0, Num::ZERO), rate, || unreachable!()),
        stays
    );
    // A keep of 100 ms, 3 ticks, is kept the least, 9; a spread of 100 ms adds 0 to 3 ticks.
    let short = OnDeath::Ways(Box::new([way(Bits256::ALL, 1, 0, [100, 0])]));
    assert_eq!(
        short.take(fell(0, Num::ZERO), rate, draws).kept,
        Some(SimTick::FRAME_MOST)
    );
    let spread = OnDeath::Ways(Box::new([way(Bits256::ALL, 1, 0, [1000, 100])]));
    let seeds = (0..64).map(|entity| {
        let draws = || {
            Rng::new(
                &SegmentSeed::ZERO,
                RngStream::new("test.death"),
                entity,
                Tick::ZERO,
            )
        };
        spread
            .take(fell(0, Num::ZERO), rate, draws)
            .kept
            .unwrap()
            .get()
    });
    let mut seen = seeds.collect::<Vec<_>>();
    seen.sort_unstable();
    seen.dedup();
    assert_eq!(seen, [30, 31, 32, 33]);
}
