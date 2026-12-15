use core::sync::atomic::{AtomicU64, Ordering};

/// A count that only grows, which several threads add to, as an outside API shares its owner
/// among them: relaxed, as a sample reads a total and orders it against nothing. A reader takes
/// its windows by a [`Counter`](crate::Counter) it advances to the total.
#[derive(Debug, Default)]
pub struct SharedCounter {
    total: AtomicU64,
}

impl SharedCounter {
    pub const fn new() -> Self {
        Self {
            total: AtomicU64::new(0),
        }
    }

    pub fn add(&self, amount: u64) {
        self.total.fetch_add(amount, Ordering::Relaxed);
    }

    pub fn total(&self) -> u64 {
        self.total.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests;
