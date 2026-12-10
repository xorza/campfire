use std::cmp::Ordering;

use campfire_math::{Direction, FloorRoot, Num, RoundedRoot, Vec3};

/// How near a straight path comes to a body: its nearest distance against a reach, an end's
/// exactly, by squares, and the path's line's to the nearest bit, and the place along the path of
/// its nearest point, to the nearest bit (07-determinism-core.md, Exact where it fits).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Approach {
    pub(crate) nearest: Ordering,
    pub(crate) place: Num,
}

/// Where a path comes nearest a point: at its start, at its end, or between them, where the
/// distance is the path's line's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stretch {
    Start,
    End,
    Between,
}

impl Approach {
    /// The approach of the path `path` to a circle of `radius` centered `center` from its start,
    /// against `reach`: to the center against the sum, which past every number reaches every
    /// distance.
    pub(crate) fn of_circle(path: Vec3, center: Vec3, reach: Num, radius: Num) -> Self {
        Self::of(path, center, Self::circle_reach(reach, radius))
    }

    /// `of_circle`'s order alone, which takes no direction where the path comes nearest at an
    /// end.
    pub(crate) fn nearest_of_circle(path: Vec3, center: Vec3, reach: Num, radius: Num) -> Ordering {
        Self::nearest_of(path, center, Self::circle_reach(reach, radius))
    }

    /// The approach of the path `path`, the offset from its start to its end, to the point `off`
    /// from its start, against `reach`; a negative reach is nearer than any distance. Beyond an
    /// end the distance is the end's, its square against the reach's, as `point_order` has it,
    /// so a path of no length orders as `Vec3::distance_order` does; between them it is the
    /// distance from the path's line.
    pub(crate) fn of(path: Vec3, off: Vec3, reach: Num) -> Self {
        let Some(reach) = Self::units(reach) else {
            return Self {
                nearest: Ordering::Greater,
                place: Num::ZERO,
            };
        };
        let place = |bits: i128| Num::from_bits(i64::try_from(bits).expect("a place on a path"));
        match Self::stretch(path, off) {
            Stretch::Start => Self {
                nearest: Self::point_order(off.length_squared_bits(), reach),
                place: Num::ZERO,
            },
            Stretch::End => Self {
                nearest: Self::point_order((off - path).length_squared_bits(), reach),
                place: place(path.length_squared_bits().nearest_root().cast_signed()),
            },
            Stretch::Between => {
                let direction = Self::direction(path);
                Self {
                    nearest: direction.apart(off.to_bits()).cast_unsigned().cmp(&reach),
                    place: place(direction.along(off.to_bits())),
                }
            }
        }
    }

    /// `of`'s order alone, which takes no direction where the path comes nearest at an end.
    pub(crate) fn nearest_of(path: Vec3, off: Vec3, reach: Num) -> Ordering {
        let Some(reach) = Self::units(reach) else {
            return Ordering::Greater;
        };
        match Self::stretch(path, off) {
            Stretch::Start => Self::point_order(off.length_squared_bits(), reach),
            Stretch::End => Self::point_order((off - path).length_squared_bits(), reach),
            Stretch::Between => Self::between(path, off, reach),
        }
    }

    /// How a point's square distance `square` orders against `reach`, exactly, with no root:
    /// `Less` when `square < reach²`, `Equal` when they are equal. A reach is at most 2⁶³, so its
    /// square fits, and the wrapping step skips the check a release build makes.
    const fn point_order(square: u128, reach: u128) -> Ordering {
        debug_assert!(reach <= 1 << 63);
        let reach = reach.wrapping_mul(reach);
        if square < reach {
            Ordering::Less
        } else if square == reach {
            Ordering::Equal
        } else {
            Ordering::Greater
        }
    }

    /// How the distance of `off` from the line of `path`, as the path's direction measures it, to
    /// the nearest unit and within 1.4 of the true one (07-determinism-core.md, Exact where it
    /// fits), lies against `reach`. The true distance is `|C| / |path|`, with `C` the exact cross
    /// product of `off` and `path`, and `|C|` lies from its largest axis to the sum of its axes,
    /// one and the same on a planar map: the largest axis at least `(reach + 3) ⌈|path|⌉` puts the
    /// distance at least three units past the reach, so its measure past it; the sum below `(reach
    /// − 2) ⌊|path|⌋` more than two units short, so its measure short of it. Only the band between
    /// takes the direction. Offsets within twice the world's bound keep each product below 2⁹², and
    /// each bound below 2¹¹¹, so the wrapping steps skip the checks a release build makes.
    fn between(path: Vec3, off: Vec3, reach: u128) -> Ordering {
        let ([px, py, pz], [ox, oy, oz]) = (path.to_bits(), off.to_bits());
        let cross = |a: i128, b: i128, c: i128, d: i128| {
            a.wrapping_mul(b)
                .wrapping_sub(c.wrapping_mul(d))
                .unsigned_abs()
        };
        let axes = [
            cross(oy, pz, oz, py),
            cross(oz, px, ox, pz),
            cross(ox, py, oy, px),
        ];
        let largest = axes[0].max(axes[1]).max(axes[2]);
        let sum = axes[0].wrapping_add(axes[1]).wrapping_add(axes[2]);
        let square = path.length_squared_bits();
        let root = square.floor_root();
        let ceiling = root.wrapping_add(u128::from(root.wrapping_mul(root) < square));
        if largest >= reach.wrapping_add(3).wrapping_mul(ceiling) {
            Ordering::Greater
        } else if reach >= 2 && sum < (reach - 2).wrapping_mul(root) {
            Ordering::Less
        } else {
            let apart = Self::direction(path).apart(off.to_bits());
            apart.cast_unsigned().cmp(&reach)
        }
    }

    /// Where `path` comes nearest `off`: at its start when `off` lies at or behind it, a path of
    /// no length among them; at its end at or past it; else between.
    fn stretch(path: Vec3, off: Vec3) -> Stretch {
        let along: i128 = off
            .to_bits()
            .iter()
            .zip(path.to_bits())
            .map(|(a, b)| a * b)
            .sum();
        if along <= 0 {
            Stretch::Start
        } else if along.cast_unsigned() >= path.length_squared_bits() {
            Stretch::End
        } else {
            Stretch::Between
        }
    }

    /// `reach` in bits, as a distance in bits orders against it; `None` when negative.
    fn units(reach: Num) -> Option<u128> {
        (reach >= Num::ZERO).then(|| u128::from(reach.to_bits().cast_unsigned()))
    }

    /// The direction of a path that runs past its start.
    fn direction(path: Vec3) -> Direction<3> {
        Direction::of(path.to_bits()).expect("a path that runs past its start has a length")
    }

    /// A reach and a radius, summed, which past every number reaches every distance.
    fn circle_reach(reach: Num, radius: Num) -> Num {
        reach.checked_add(radius).unwrap_or(Num::MAX)
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use std::cmp::Ordering;

    use campfire_math::{Num, Vec3};

    use crate::approach::Approach;

    /// Whether the path `path`, the offset from its start to its end, comes closer than `reach`
    /// to the point `off` from its start, exactly: the test that a crate's own of a path and a
    /// circle must agree with.
    pub fn path_comes_closer(path: Vec3, off: Vec3, reach: Num) -> bool {
        Approach::nearest_of(path, off, reach) == Ordering::Less
    }
}

#[cfg(test)]
mod tests;
