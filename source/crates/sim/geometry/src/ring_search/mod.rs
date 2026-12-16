use campfire_math::{Num, Rounding, SinCos, Vec3};

use crate::error::RingsError;

/// A search of rings about `center` for the first point a test passes, as Zero Hour's
/// `PartitionManager::findPositionAround` samples them: the inner ring at `start` alone, then each
/// ring a gap farther out, through the outer, at angles of the gap × 60° over the ring's radius
/// plus 1 apart, from `start` each way in turn (04-capabilities/navigation.md, A flier lands where
/// Zero Hour's transport lands; 09-zero-hour.md, A start is turned and ringed).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RingSearch {
    pub center: Vec3,
    pub rings: Rings,
    /// The angle each ring starts at, in degrees from `+x`, as a facing turns.
    pub start: Num,
}

/// The rings of a search: from `inner` to `outer`, `gap` apart, at most `MAX_SAMPLES` angles a
/// ring, so at most a third as many rings, checked where they are made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rings {
    inner: Num,
    outer: Num,
    gap: Num,
}

impl Rings {
    /// The most angles a search takes on one ring, each tried both ways: as the outer ring of
    /// radius `r` takes 3 × (`r` + 1) / gap, a search takes at most 1366 rings.
    pub const MAX_SAMPLES: i64 = 4096;

    /// The rings from `inner` to `outer`, `gap` apart; an error for a gap not above 0, an inner
    /// ring below 0 or past the outer, or an outer ring of more samples than a search takes.
    pub fn new(inner: Num, outer: Num, gap: Num) -> Result<Self, RingsError> {
        if gap <= Num::ZERO {
            return Err(RingsError::Gap(gap));
        }
        if inner < Num::ZERO || outer < inner {
            return Err(RingsError::Radii { inner, outer });
        }
        let rings = Self { inner, outer, gap };
        if rings
            .samples(outer)
            .is_none_or(|samples| samples > Self::MAX_SAMPLES)
        {
            return Err(RingsError::Samples);
        }
        Ok(rings)
    }

    /// The angle between the samples of the ring of radius `distance`, in degrees, and how many
    /// it takes each way: ⌈180° over the angle⌉, one at the inner ring.
    fn spacing(self, distance: Num) -> Option<(Num, i64)> {
        if distance == self.inner {
            return Some((Num::ZERO, 1));
        }
        let spacing = (self.gap.checked_mul_int(60)?)
            .checked_div(distance.checked_add(Num::ONE)?, Rounding::NearestEven)?;
        let samples = Num::int(180).checked_div(spacing, Rounding::NearestEven)?;
        Some((spacing, samples.ceil()))
    }

    fn samples(self, distance: Num) -> Option<i64> {
        self.spacing(distance).map(|(_, samples)| samples)
    }
}

impl RingSearch {
    /// The first point of its rings, within the bound of the world, where `passes` holds; none
    /// when none does.
    pub fn first(self, mut passes: impl FnMut(Vec3) -> bool) -> Option<Vec3> {
        let Self {
            center,
            rings,
            start,
        } = self;
        let mut distance = rings.inner;
        while distance <= rings.outer {
            let (spacing, samples) = rings.spacing(distance)?;
            let at = |degrees: Num| {
                let SinCos { sin, cos } = SinCos::of_degrees(degrees);
                let x = distance.checked_mul(cos, Rounding::NearestEven)?;
                let z = distance.checked_mul(sin, Rounding::NearestEven)?;
                let at = center.checked_add(Vec3::new(x, Num::ZERO, -z))?;
                at.within_bound().then_some(at)
            };
            for sample in 0..samples {
                let turn = spacing.checked_mul_int(sample)?;
                let ways = [start.checked_add(turn), start.checked_sub(turn)];
                let ways = if sample == 0 { &ways[..1] } else { &ways[..] };
                for &way in ways {
                    if let Some(at) = way.and_then(at)
                        && passes(at)
                    {
                        return Some(at);
                    }
                }
            }
            distance = distance.checked_add(rings.gap)?;
        }
        None
    }
}

#[cfg(test)]
mod tests;
