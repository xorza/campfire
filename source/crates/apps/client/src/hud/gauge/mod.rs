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

/// A cooldown as the client follows it: the ticks it had left when the client saw it start, which
/// the gauge spans, and the ticks it has left now. A wait, which holds the ready tick off while
/// the slot's action is blocked, holds the ticks left, so the gauge holds too.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Cooling {
    pub(crate) total: Ticks,
    pub(crate) left: Ticks,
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
    /// The cooldown of `left` ticks left, followed on from `before`: one with more left than
    /// before started again, and spans what it has left.
    pub(crate) fn after(before: Option<Self>, left: Ticks) -> Self {
        match before {
            Some(before) if left <= before.left => Self { left, ..before },
            _ => Self { total: left, left },
        }
    }

    /// How far the gauge has filled: 0 when the client saw the cooldown start, 1 once the
    /// ability is ready.
    #[expect(
        clippy::cast_precision_loss,
        reason = "a cooldown lasts far fewer ticks than an f32 counts exactly"
    )]
    pub(crate) fn filled(self) -> f32 {
        let total = self.total.get();
        if total == 0 {
            return 1.0;
        }
        (total - self.left.get().min(total)) as f32 / total as f32
    }
}

#[cfg(test)]
mod tests;
