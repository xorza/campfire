use core::time::Duration;

use crate::link_estimate::LinkEstimate;

/// What the input delay reads of a client's link: its latency's estimate, none before the first
/// sample, and the most its server's packets lie apart while the server runs, the link's
/// heartbeat.
#[derive(Debug, Clone, Copy)]
pub(crate) struct LinkTiming {
    pub(crate) estimate: Option<LinkEstimate>,
    pub(crate) heartbeat: Duration,
}
