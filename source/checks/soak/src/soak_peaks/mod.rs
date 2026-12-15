use derive_more::Display;

/// The peaks of a half of the soak: its live heap, its entities and its archetypes.
#[derive(Debug, Display, Default, Clone, Copy, PartialEq, Eq)]
#[display("heap {heap_bytes} B, {entities} entities, {archetypes} archetypes")]
pub(crate) struct SoakPeaks {
    pub(crate) heap_bytes: u64,
    pub(crate) entities: u32,
    pub(crate) archetypes: usize,
}

/// A count whose peak over the second half passed its peak over the first.
#[derive(Debug, Display, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SoakFailure {
    #[display(
        "the live heap's peak grew from {first} B to {second} B, past a margin of {margin} B"
    )]
    Heap {
        first: u64,
        second: u64,
        margin: u64,
    },
    #[display("the entities' peak grew from {first} to {second}")]
    Entities { first: u32, second: u32 },
    #[display("the archetypes' peak grew from {first} to {second}")]
    Archetypes { first: usize, second: usize },
}

impl SoakPeaks {
    /// Keeps each of `now`'s counts past its peak.
    pub(crate) fn record(&mut self, now: Self) {
        self.heap_bytes = self.heap_bytes.max(now.heap_bytes);
        self.entities = self.entities.max(now.entities);
        self.archetypes = self.archetypes.max(now.archetypes);
    }
}

impl SoakFailure {
    /// The spread of the heap's peak between runs of one build, which a grown peak must pass
    /// before it is a leak (02-engine-core.md, A soak finds a leak).
    const HEAP_MARGIN_BYTES: u64 = 0;

    /// Each count of `second`, the second half's peaks, past `first`'s: the heap's past its
    /// margin, the entities' and the archetypes' past none.
    pub(crate) fn of(first: SoakPeaks, second: SoakPeaks) -> Vec<Self> {
        let mut failures = Vec::new();
        let margin = Self::HEAP_MARGIN_BYTES;
        if second.heap_bytes > first.heap_bytes.saturating_add(margin) {
            failures.push(Self::Heap {
                first: first.heap_bytes,
                second: second.heap_bytes,
                margin,
            });
        }
        if second.entities > first.entities {
            failures.push(Self::Entities {
                first: first.entities,
                second: second.entities,
            });
        }
        if second.archetypes > first.archetypes {
            failures.push(Self::Archetypes {
                first: first.archetypes,
                second: second.archetypes,
            });
        }
        failures
    }
}

#[cfg(test)]
mod tests;
