use crate::sample_window::SampleWindow;

/// A count that only grows, and where each window last took it, so a take gives the window's
/// increase. An owner one thread writes adds to it; a total another source keeps, a
/// [`SharedCounter`](crate::SharedCounter)'s or the OS's, is brought in by `advance_to`.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Counter {
    total: u64,
    taken: [u64; 2],
}

impl Counter {
    pub const fn add(&mut self, amount: u64) {
        self.total += amount;
    }

    /// Takes `total`, a newer reading of the count this counter follows.
    pub fn advance_to(&mut self, total: u64) {
        assert!(
            total >= self.total,
            "a count only grows: {total} after {}",
            self.total
        );
        self.total = total;
    }

    /// The count since the counter began.
    pub const fn total(&self) -> u64 {
        self.total
    }

    /// The count since `window`'s last take.
    pub const fn take(&mut self, window: SampleWindow) -> u64 {
        let taken = &mut self.taken[window.index()];
        let increase = self.total - *taken;
        *taken = self.total;
        increase
    }
}

#[cfg(test)]
mod tests;
