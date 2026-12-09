use std::time::Instant;

/// A gateway's Epoch time, the seconds since it started, as a reply or an announcement of its
/// carried it, and when this host read it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Epoch {
    pub(crate) seconds: u32,
    pub(crate) read_at: Instant,
}

impl Epoch {
    /// Whether this time, read after `earlier`, shows that a PCP gateway lost its mappings
    /// since, as RFC 6887 §8.5 has a client decide it, in whole seconds: its time went back by
    /// more than a second, or it and this host's clock moved apart by more than a sixteenth and
    /// two seconds.
    pub(crate) fn pcp_lost_since(self, earlier: Self) -> bool {
        let (now, before) = (u64::from(self.seconds), u64::from(earlier.seconds));
        if now + 1 < before {
            return true;
        }
        let client = self.elapsed_since(earlier);
        let server = now.saturating_sub(before);
        client + 2 < server - server / 16 || server + 2 < client - client / 16
    }

    /// Whether this time, read after `earlier`, shows that a NAT-PMP gateway lost its mappings
    /// since, as RFC 6886 §3.6 has a client decide it: it is more than two seconds under the
    /// earlier time and seven eighths of what this host's clock counted since.
    pub(crate) fn nat_pmp_lost_since(self, earlier: Self) -> bool {
        let expected = u64::from(earlier.seconds) + self.elapsed_since(earlier) * 7 / 8;
        u64::from(self.seconds) + 2 < expected
    }

    /// The whole seconds this host's clock counted from `earlier`'s read to this one's.
    fn elapsed_since(self, earlier: Self) -> u64 {
        self.read_at
            .saturating_duration_since(earlier.read_at)
            .as_secs()
    }
}

#[cfg(test)]
mod tests;
