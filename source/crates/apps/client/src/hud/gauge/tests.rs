use std::num::NonZeroU8;

use super::*;

#[test]
fn a_bar_fills_from_its_left_edge_and_a_pip_from_where_its_cooldown_was_seen() {
    // A bar of 64 pixels, 16 above its stand's point, at a quarter: 16 wide, its center
    // (1 − 0.25) · 64 / 2 = 24 left of the bar's.
    let health = GaugeKind::Life { shown: None }.layout();
    assert_eq!(health.center, Vec3::new(0.0, 0.0, -16.0));
    let quarter = health.fill(0.25);
    assert_eq!(quarter.scale, Vec3::new(16.0, 1.0, THICKNESS));
    assert_eq!(quarter.translation, Vec3::new(-24.0, FRONT, 0.0));
    // Out of range, a share holds at the ends.
    assert_eq!(health.fill(1.5).scale.x, WIDE);
    assert_eq!(health.fill(-1.0).scale.x, 0.0);
    // Of four slots, the pips of slots 0 and 3 sit 1.5 steps either side, two rows down; of
    // three, slot 1 sits in the middle and slot 2 a step right; one slot sits in the middle.
    let pip = |slot, of| {
        GaugeKind::Cooldown {
            at: SlotPlace { slot, of },
            row: 2,
            cooling: None,
        }
        .layout()
        .center
    };
    let across = |steps: f32| Vec3::new(steps * PIP_STEP, 0.0, 2.0 * ROW - ABOVE);
    assert_eq!(pip(0, 4), across(-1.5));
    assert_eq!(pip(3, 4), across(1.5));
    assert_eq!([pip(1, 3), pip(2, 3)], [across(0.0), across(1.0)]);
    assert_eq!(pip(0, 1), across(0.0));
    // Slot 3's five rank ticks, a row under its pip, span its width: each (14 − 4 × 1) / 5 = 2
    // wide, the first's left edge on the pip's, the last's right edge on its right. Its learn
    // mark is as wide as the pip, and thinner.
    let tick = |rank| {
        GaugeKind::Rank {
            at: SlotPlace { slot: 3, of: 4 },
            rank,
            ranks: 5,
            row: 3,
        }
        .layout()
    };
    let (first, last) = (tick(1), tick(5));
    assert_eq!(first.width, 2.0);
    let pip_left = 1.5 * PIP_STEP - PIP / 2.0;
    assert_eq!(first.center.x - first.width / 2.0, pip_left);
    assert_eq!(last.center.x + last.width / 2.0, pip_left + PIP);
    assert_eq!(
        (first.center.z, first.thickness),
        (3.0 * ROW - ABOVE, TICK_THICKNESS)
    );
    let mark = GaugeKind::Learnable {
        at: SlotPlace { slot: 3, of: 4 },
        row: 1,
    }
    .layout();
    assert_eq!(
        (mark.width, mark.thickness, mark.center),
        (
            PIP,
            MARK_THICKNESS,
            Vec3::new(1.5 * PIP_STEP, 0.0, ROW - ABOVE)
        )
    );
    // Seen with 90 ticks left: empty then, half at 45 left, full at none.
    let left = Ticks::new;
    let seen = Cooling::after(None, left(90));
    assert_eq!(
        seen,
        Cooling {
            total: left(90),
            left: left(90)
        }
    );
    let filled = |ticks| Cooling::after(Some(seen), left(ticks)).filled();
    assert_eq!([filled(90), filled(45), filled(0)], [0.0, 0.5, 1.0]);
    // A wait holds the ticks left, and the gauge with them; once it ends the ready tick
    // moves back by the wait, which leaves them as they were: half still.
    let half = Cooling::after(Some(seen), left(45));
    assert_eq!(Cooling::after(Some(half), left(45)).filled(), 0.5);
    // A cooldown with more left than before started again: 60 left spans 60.
    let again = Cooling::after(Some(half), left(60));
    assert_eq!((again.total, again.filled()), (left(60), 0.0));
    // Seen only once ready: full.
    assert_eq!(Cooling::after(None, left(0)).filled(), 1.0);
}

#[test]
fn a_charge_tick_is_full_while_held_and_fills_while_it_comes_back() {
    // Of 3 charges back every 90 ticks, 1 held, the next back in tick 190: the first full;
    // the second empty when its recharge starts in tick 100, half in 145, full in 190; the
    // third empty.
    let rule = ChargeRule {
        max: NonZeroU8::new(3).unwrap(),
        recharge: Ticks::new(90),
    };
    let held = SlotCharges {
        count: 1,
        next: Tick::new(190),
    };
    let fill = |charge, now| GaugeKind::charge_fill(charge, held, rule, Tick::new(now));
    assert_eq!(
        [
            fill(1, 100),
            fill(2, 100),
            fill(2, 145),
            fill(2, 190),
            fill(3, 145)
        ],
        [1.0, 0.0, 0.5, 1.0, 0.0]
    );
    // Charges that come back at once are full or empty.
    let instant = ChargeRule {
        recharge: Ticks::new(0),
        ..rule
    };
    assert_eq!(
        GaugeKind::charge_fill(2, held, instant, Tick::new(100)),
        0.0
    );
    // A charge tick sits as a rank tick does: slot 1's 3 ticks span its pip.
    let tick = |charge| {
        GaugeKind::Charge {
            at: SlotPlace { slot: 1, of: 4 },
            charge,
            max: 3,
            row: 4,
        }
        .layout()
    };
    let rank = |rank| {
        GaugeKind::Rank {
            at: SlotPlace { slot: 1, of: 4 },
            rank,
            ranks: 3,
            row: 4,
        }
        .layout()
    };
    assert_eq!([tick(1), tick(3)], [rank(1), rank(3)]);
}

#[test]
fn a_share_is_current_over_max_within_zero_and_one() {
    assert_eq!(Gauge::share(Num::int(150), Num::int(600)), 0.25);
    assert_eq!(Gauge::share(Num::int(700), Num::int(600)), 1.0);
    assert_eq!(Gauge::share(Num::int(5), Num::ZERO), 0.0);
    assert_eq!(Gauge::share(Num::ZERO, Num::int(600)), 0.0);
}
