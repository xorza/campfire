use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::math::Vec3;
use bevy::transform::components::Transform;
use campfire_actions::{ChargeRule, SlotCharges};
use campfire_common::{Tick, Ticks};
use campfire_math::{Num, Rounding};
use campfire_units::PoolId;

use crate::view::float_num::FloatNum;

/// A bar over a unit, a child of the root of the unit's drawing: its life, or, for the player's
/// own avatar, another pool, the cooldown of one ability slot, a rank of one, or a mark that one
/// may learn its next rank. It draws with two children: a back of its full width, and `fill`.
#[derive(Component, Debug)]
pub(crate) struct Gauge {
    pub(crate) kind: GaugeKind,
    pub(crate) fill: Entity,
}

/// What a gauge shows, and what it remembers to show it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GaugeKind {
    /// The unit's life pool; `shown` is the life it showed last, so a drop marks a hit.
    Life { shown: Option<Num> },
    /// Another pool of the unit, in row `row` of the stack.
    Pool { pool: PoolId, row: u8 },
    /// The cooldown of the ability slot at `at`, in row `row`; `cooling` is the cooldown in view,
    /// once one starts.
    Cooldown {
        at: SlotPlace,
        row: u8,
        cooling: Option<Cooling>,
    },
    /// Rank `rank`, from 1, of the `ranks` of the ability slot at `at`, a tick in row `row` under
    /// its cooldown: full once learned.
    Rank {
        at: SlotPlace,
        rank: u8,
        ranks: u8,
        row: u8,
    },
    /// The mark over the ability slot at `at`, in row `row`, shown while the unit may learn its
    /// next rank.
    Learnable { at: SlotPlace, row: u8 },
    /// Charge `charge`, from 1, of the `max` of the ability slot at `at`, a tick in row `row`
    /// under its cooldown: full while the slot holds it, filling while it comes back.
    Charge {
        at: SlotPlace,
        charge: u8,
        max: u8,
        row: u8,
    },
}

/// An ability slot's place in the own avatar's row of slots: its index, and how many the row
/// holds, which it centers on the stand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SlotPlace {
    pub(crate) slot: u8,
    pub(crate) of: u16,
}

impl SlotPlace {
    /// Its pip's center across the stand: the row of `of` pips, a step apart, centered.
    fn across(self) -> f32 {
        (f32::from(self.slot) - (f32::from(self.of) - 1.0) / 2.0) * PIP_STEP
    }
}

/// A cooldown as the client saw it start: the tick the ability is ready again, and the tick the
/// client first saw that, from which the gauge fills.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Cooling {
    pub(crate) ready_at: Tick,
    pub(crate) seen_at: Tick,
}

// Each length is in pixels of the screen, as a stand's scale makes one of its units a pixel
// (02-engine-core.md, Bars in screen space).
/// How far above its stand's point, the top of its unit's drawing, the life bar stands.
const ABOVE: f32 = 16.0;
/// A bar's thickness, and the step from one row to the next.
const THICKNESS: f32 = 6.0;
const ROW: f32 = 8.0;
/// The pool bars' width.
const WIDE: f32 = 64.0;
/// A level's badge's side, and its gap from the life bar's left end.
const BADGE: f32 = 12.0;
const BADGE_GAP: f32 = 2.0;
/// A cooldown pip's width, and the step from one pip to the next.
const PIP: f32 = 14.0;
const PIP_STEP: f32 = 16.0;
/// A rank tick's thickness, and the gap between the ticks of one pip.
const TICK_THICKNESS: f32 = 3.0;
const TICK_GAP: f32 = 1.0;
/// The learn mark's thickness.
const MARK_THICKNESS: f32 = 3.0;
/// How far in front of its back a fill lies, so the two never fight for a pixel's depth.
const FRONT: f32 = 0.5;

impl Gauge {
    /// `current` of `max`, as a share from 0 to 1; 0 when the maximum is not positive.
    pub(crate) fn share(current: Num, max: Num) -> f32 {
        if max <= Num::ZERO {
            return 0.0;
        }
        let ratio = current
            .checked_div(max, Rounding::NearestEven)
            .unwrap_or(Num::ZERO);
        ratio.float().clamp(0.0, 1.0)
    }
}

impl GaugeKind {
    /// The bar's width, and its center from its stand's point, in the plane that faces the
    /// camera: x across, z down the stack, the life bar `ABOVE` the point and each row under it.
    pub(crate) fn layout(self) -> Layout {
        let down = |row: u8| f32::from(row) * ROW - ABOVE;
        match self {
            Self::Life { .. } => Layout {
                width: WIDE,
                thickness: THICKNESS,
                center: Vec3::new(0.0, 0.0, down(0)),
            },
            Self::Pool { row, .. } => Layout {
                width: WIDE,
                thickness: THICKNESS,
                center: Vec3::new(0.0, 0.0, down(row)),
            },
            Self::Cooldown { at, row, .. } => Layout {
                width: PIP,
                thickness: THICKNESS,
                center: Vec3::new(at.across(), 0.0, down(row)),
            },
            Self::Rank {
                at,
                rank: index,
                ranks: count,
                row,
            }
            | Self::Charge {
                at,
                charge: index,
                max: count,
                row,
            } => {
                let count = f32::from(count);
                let width = (PIP - (count - 1.0) * TICK_GAP) / count;
                let left = at.across() - PIP / 2.0 + width / 2.0;
                Layout {
                    width,
                    thickness: TICK_THICKNESS,
                    center: Vec3::new(
                        left + f32::from(index - 1) * (width + TICK_GAP),
                        0.0,
                        down(row),
                    ),
                }
            }
            Self::Learnable { at, row } => Layout {
                width: PIP,
                thickness: MARK_THICKNESS,
                center: Vec3::new(at.across(), 0.0, down(row)),
            },
        }
    }
}

/// Where a bar sits in its stack, and how wide it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Layout {
    pub(crate) width: f32,
    pub(crate) thickness: f32,
    pub(crate) center: Vec3,
}

impl Layout {
    /// The badge of its unit's level on its stand: left of the life bar, at its height, in front
    /// of the bars, as Zero Hour's `Drawable::drawVeterancy` draws its chevron by the health bar
    /// (02-engine-core.md, A level shows its icon).
    pub(crate) fn badge() -> Transform {
        let left = -(WIDE / 2.0 + BADGE_GAP + BADGE / 2.0);
        Transform::from_translation(Vec3::new(left, FRONT, -ABOVE))
            .with_scale(Vec3::new(BADGE, 1.0, BADGE))
    }

    /// The icon of a tag's mark, of `width` by `height` pixels, on its stand: its left edge at the
    /// life bar's left end and its bottom on the bar's top, in front of the bars, as Zero Hour's
    /// `Drawable::drawDisabled` draws its icon at the health bar's left over its top
    /// (02-engine-core.md, A tag's mark may show an icon).
    pub(crate) fn tag_icon(width: f32, height: f32) -> Transform {
        let left = -WIDE / 2.0 + width / 2.0;
        let up = -(ABOVE + THICKNESS / 2.0 + height / 2.0);
        Transform::from_translation(Vec3::new(left, FRONT, up))
            .with_scale(Vec3::new(width, 1.0, height))
    }

    /// The back's transform, relative to the gauge.
    pub(crate) const fn back(self) -> Transform {
        Transform::from_scale(Vec3::new(self.width, 1.0, self.thickness))
    }

    /// The fill's transform, relative to the gauge, for `fraction` of the bar: from the left edge,
    /// and just in front of the back.
    pub(crate) fn fill(self, fraction: f32) -> Transform {
        let fraction = fraction.clamp(0.0, 1.0);
        let left = -(1.0 - fraction) * self.width / 2.0;
        Transform::from_translation(Vec3::new(left, FRONT, 0.0)).with_scale(Vec3::new(
            fraction * self.width,
            1.0,
            self.thickness,
        ))
    }

    /// The gauge's transform on its unit's stand, which faces the camera.
    pub(crate) const fn place(self) -> Transform {
        Transform::from_translation(self.center)
    }
}

impl GaugeKind {
    /// How full charge tick `charge`, from 1, is at tick `now`, of a slot that holds `held` under
    /// `rule`: full while the slot holds it; the one after the last held filling over the
    /// recharge until `held.next`; empty past it.
    #[expect(
        clippy::cast_precision_loss,
        reason = "a recharge lasts far fewer ticks than an f32 counts exactly"
    )]
    pub(crate) fn charge_fill(charge: u8, held: SlotCharges, rule: ChargeRule, now: Tick) -> f32 {
        if charge <= held.count {
            return 1.0;
        }
        let total = rule.recharge.get();
        if charge > held.count + 1 || total == 0 {
            return 0.0;
        }
        let left = held.next.since(now).map_or(0, Ticks::get).min(total);
        (total - left) as f32 / total as f32
    }
}

impl Cooling {
    /// How far the gauge has filled at tick `now`: 0 when the client saw the cooldown start, 1
    /// once the ability is ready.
    #[expect(
        clippy::cast_precision_loss,
        reason = "a cooldown lasts far fewer ticks than an f32 counts exactly"
    )]
    pub(crate) fn filled(self, now: Tick) -> f32 {
        let total = self.ready_at.since(self.seen_at).map_or(0, Ticks::get);
        if total == 0 {
            return 1.0;
        }
        let elapsed = now.since(self.seen_at).map_or(0, Ticks::get).min(total);
        elapsed as f32 / total as f32
    }
}

#[cfg(test)]
mod tests {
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
        // Seen in tick 100, ready in 190: empty then, half in 145, full from 190.
        let cooling = Cooling {
            ready_at: Tick::new(190),
            seen_at: Tick::new(100),
        };
        let filled = |tick| cooling.filled(Tick::new(tick));
        assert_eq!(
            [filled(100), filled(145), filled(190), filled(400)],
            [0.0, 0.5, 1.0, 1.0]
        );
        // Seen only once ready: full.
        let ready = Cooling {
            ready_at: Tick::new(50),
            seen_at: Tick::new(60),
        };
        assert_eq!(ready.filled(Tick::new(60)), 1.0);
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
}
