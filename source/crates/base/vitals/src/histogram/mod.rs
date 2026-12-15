use core::num::NonZeroU64;

use serde::{Deserialize, Serialize};

use crate::sample_window::SampleWindow;

/// The buckets of a `u64`: 8 of values under 8, then 8 for each power of two from 2³ to 2⁶³.
const BUCKETS: usize = 8 * 62;

/// The values a histogram's windows recorded, by log-linear buckets of eight linear sub-buckets to
/// each power of two, an error of at most 12.5 %, found by the value's highest bit with no search,
/// as HdrHistogram's are; and each window's exact maximum (02-engine-core.md, A histogram is
/// log-linear and fixed). One thread records into it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Histogram {
    windows: Box<[Buckets; 2]>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Buckets {
    counts: [u64; BUCKETS],
    count: u64,
    max: u64,
}

/// What a window recorded: its count, its median and 99th percentile, each the upper bound of its
/// bucket and never past the maximum, so a quantile never reads lower than the truth, and its
/// maximum.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistogramSummary {
    pub count: NonZeroU64,
    pub median: u64,
    pub p99: u64,
    pub max: u64,
}

impl Histogram {
    pub fn new() -> Self {
        Self {
            windows: Box::new([Buckets::EMPTY, Buckets::EMPTY]),
        }
    }

    pub fn record(&mut self, value: u64) {
        self.windows[SampleWindow::Second.index()].record(value);
    }

    /// What `window` recorded since its last take, none if nothing; the second's take adds its
    /// records to the period's.
    pub fn take(&mut self, window: SampleWindow) -> Option<HistogramSummary> {
        let [second, period] = &mut *self.windows;
        let summary = match window {
            SampleWindow::Second => {
                period.add(second);
                second.summary()
            }
            SampleWindow::Period => period.summary(),
        };
        self.windows[window.index()] = Buckets::EMPTY;
        summary
    }
}

impl Default for Histogram {
    fn default() -> Self {
        Self::new()
    }
}

impl Buckets {
    const EMPTY: Self = Self {
        counts: [0; BUCKETS],
        count: 0,
        max: 0,
    };

    const fn record(&mut self, value: u64) {
        self.counts[bucket(value)] += 1;
        self.count += 1;
        if value > self.max {
            self.max = value;
        }
    }

    fn add(&mut self, other: &Self) {
        for (count, other) in self.counts.iter_mut().zip(&other.counts) {
            *count += other;
        }
        self.count += other.count;
        self.max = self.max.max(other.max);
    }

    fn summary(&self) -> Option<HistogramSummary> {
        let count = NonZeroU64::new(self.count)?;
        Some(HistogramSummary {
            count,
            median: self.quantile(count, 1, 2),
            p99: self.quantile(count, 99, 100),
            max: self.max,
        })
    }

    /// The least bucket's upper bound under which `numerator / denominator` of the records fall,
    /// at most the maximum.
    fn quantile(&self, count: NonZeroU64, numerator: u64, denominator: u64) -> u64 {
        let rank =
            (u128::from(count.get()) * u128::from(numerator)).div_ceil(u128::from(denominator));
        let mut below = 0_u128;
        for (index, &bucket_count) in self.counts.iter().enumerate() {
            below += u128::from(bucket_count);
            if below >= rank {
                return upper_bound(index).min(self.max);
            }
        }
        unreachable!("the buckets hold every record")
    }
}

/// The bucket of `value`: itself under 8; else, of highest bit `e`, `8·(e − 2)` and the three
/// bits below the highest.
const fn bucket(value: u64) -> usize {
    if value < 8 {
        return value as usize;
    }
    let highest = value.ilog2();
    let sub = (value >> (highest - 3)) & 7;
    (8 * (highest - 2)) as usize + sub as usize
}

/// The largest value of bucket `index`.
const fn upper_bound(index: usize) -> u64 {
    if index < 8 {
        return index as u64;
    }
    let highest = (index / 8) as u32 + 2;
    let sub = (index % 8) as u64;
    let width = 1_u64 << (highest - 3);
    // `(8 + sub) · width` is at most 15 · 2⁶⁰, so adding `width − 1` stays within `u64`.
    (8 + sub) * width + (width - 1)
}

#[cfg(test)]
mod tests;
