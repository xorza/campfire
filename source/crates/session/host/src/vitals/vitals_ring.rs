use core::iter::Chain;
use core::slice;

/// The last minute of an app's samples, one a second, oldest first; its slots are allocated as
/// it starts, and a sample takes the place of the oldest once it is full, through `clone_from`,
/// so a sample's own buffers are kept (02-engine-core.md, One sample a second, a ring of a minute).
#[derive(Debug, Clone)]
pub struct VitalsRing<S> {
    samples: Vec<S>,
    /// The slot of the oldest sample once the ring is full.
    oldest: usize,
}

impl<S: Clone> VitalsRing<S> {
    /// The samples the ring keeps: a minute of seconds.
    pub const LEN: usize = 60;

    pub fn new() -> Self {
        Self {
            samples: Vec::with_capacity(Self::LEN),
            oldest: 0,
        }
    }

    pub fn push(&mut self, sample: &S) {
        if self.samples.len() < Self::LEN {
            self.samples.push(sample.clone());
            return;
        }
        self.samples[self.oldest].clone_from(sample);
        self.oldest = (self.oldest + 1) % Self::LEN;
    }
}

impl<S> VitalsRing<S> {
    pub const fn len(&self) -> usize {
        self.samples.len()
    }

    pub const fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    /// The samples, oldest first.
    pub fn iter(&self) -> Chain<slice::Iter<'_, S>, slice::Iter<'_, S>> {
        let (newer, older) = self.samples.split_at(self.oldest);
        older.iter().chain(newer)
    }

    pub fn latest(&self) -> Option<&S> {
        self.iter().next_back()
    }
}

impl<S: Clone> Default for VitalsRing<S> {
    fn default() -> Self {
        Self::new()
    }
}

impl<'a, S> IntoIterator for &'a VitalsRing<S> {
    type Item = &'a S;
    type IntoIter = Chain<slice::Iter<'a, S>, slice::Iter<'a, S>>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ring_keeps_the_last_minute_oldest_first() {
        let mut ring = VitalsRing::new();
        assert_eq!(ring.latest(), None);
        for second in 0..3_u32 {
            ring.push(&second);
        }
        assert_eq!(ring.iter().copied().collect::<Vec<_>>(), [0, 1, 2]);
        assert_eq!(ring.latest(), Some(&2));
        // 62 seconds in all: 0 and 1 gave their slots to 60 and 61.
        for second in 3..62_u32 {
            ring.push(&second);
        }
        assert_eq!(ring.len(), 60);
        let kept: Vec<u32> = ring.iter().copied().collect();
        assert_eq!(kept, (2..62).collect::<Vec<_>>());
        assert_eq!(ring.latest(), Some(&61));
        assert_eq!(ring.samples.capacity(), 60);
    }
}
