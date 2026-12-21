//! Receive-side packet conditioning: a [`LinkModel`] applied to the datagrams an endpoint receives.
use campfire_net_core::Instant;

use crate::link_conditioning::LinkConditioning;
use crate::link_model::LinkModel;
use crate::link_model_run::LinkModelRun;
use crate::ready_buffer::ReadyBuffer;
use crate::stream_seed::StreamSeed;

/// Generic receive-side packet conditioner (11-net-stack/packet-session.md, The link conditioner
/// goes into the endpoint, before the packet sessions).
///
/// `LinkConditioner` delays, drops and duplicates payloads according to a [`LinkModel`], so a
/// developer plays over a real IO with an emulated network in front of it. It holds each payload
/// it delays: a model's rate bounds them by its queue, and with no rate they are the traffic of
/// one latency, a development tool's, which the endpoint takes a hold's room of at a time.
#[derive(Debug, Clone)]
pub struct LinkConditioner<P> {
    model: LinkModel,
    run: LinkModelRun,
    /// Payloads waiting for their emulated delivery instant.
    time_queue: ReadyBuffer<Instant, P>,
}

impl<P: Clone> LinkConditioner<P> {
    /// Creates an empty conditioner of `conditioning`, or of a model whose draws follow seed 0.
    pub fn new(conditioning: impl Into<LinkConditioning>) -> Self {
        let conditioning = conditioning.into();
        Self {
            run: LinkModelRun::new(StreamSeed::new(conditioning.seed)),
            model: conditioning.model,
            time_queue: ReadyBuffer::new(),
        }
    }

    /// Applies the model to `packet`, of `bytes` bytes, received at `instant`.
    ///
    /// Dropped packets are discarded immediately. Delivered packets are queued by their emulated
    /// delivery instant, twice when the model duplicates them.
    pub fn condition_packet(&mut self, packet: P, bytes: usize, instant: Instant) {
        if let Some(arrival) = self.run.admit(&self.model, bytes, instant) {
            self.time_queue.push_arrival(arrival, packet);
        }
    }

    /// The next packet whose delivery instant has elapsed.
    pub fn pop_packet(&mut self, instant: Instant) -> Option<P> {
        self.time_queue.pop_ready(&instant)
    }

    /// The instant the next held packet is due at.
    pub fn next_due(&self) -> Option<Instant> {
        self.time_queue.next_key().copied()
    }
}

#[cfg(test)]
mod tests;
