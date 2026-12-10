use campfire_net_channels::ChannelTypeId;
use campfire_net_channels::internals::ChannelCounts;
use campfire_net_stepper::Stepper;
use campfire_net_stepper::StepperSetup;

use super::*;
use crate::fixtures::protocol::{Channel1, channel_id};
use crate::fixtures::transport_layer::TransportStack;

/// A 5-byte message counts 5 bytes sent on the client and 5 received on the server, and
/// nothing the other way.
#[test]
fn one_message_counts_on_both_sides() {
    let mut stepper = Stepper::new(TransportStack::default(), StepperSetup::single());
    let channel = ChannelTypeId::of::<Channel1>();
    let read = |stepper: &Stepper<TransportStack>, client: bool| {
        let link = if client {
            stepper.client(0)
        } else {
            stepper.client_of(0)
        };
        link.get::<Transport>()
            .unwrap()
            .channels()
            .channel_counts(channel)
    };
    let (client_before, server_before) = (read(&stepper, true), read(&stepper, false));

    let channel_id = channel_id::<Channel1>(stepper.client_app(0));
    stepper.client_mut(0).get_mut::<Transport>().unwrap().send(
        channel_id,
        Bytes::from_static(b"Hello"),
        1.0,
    );
    stepper.frame_step(1);

    let sent = read(&stepper, true) - client_before;
    let received = read(&stepper, false) - server_before;
    assert_eq!(
        (sent, received),
        (
            ChannelCounts {
                sent_bytes: 5,
                sent_messages: 1,
                received_bytes: 0
            },
            ChannelCounts {
                sent_bytes: 0,
                sent_messages: 0,
                received_bytes: 5
            }
        )
    );
}

/// A raw message the server sends on the stack's channel reaches the client's transport.
#[test]
fn a_raw_message_reaches_the_client() {
    let mut stepper = Stepper::new(TransportStack::default(), StepperSetup::single());
    let channel_id = channel_id::<Channel1>(stepper.server_app());
    stepper
        .client_of_mut(0)
        .get_mut::<Transport>()
        .unwrap()
        .send(channel_id, Bytes::from_static(b"hello"), 1.0);
    stepper.frame_step(2);
    let mut client = stepper.client_mut(0);
    let mut transport = client.get_mut::<Transport>().unwrap();
    let received = transport
        .receivers_mut()
        .find_map(ChannelReceiver::read_message)
        .map(|message| message.bytes);
    assert_eq!(received, Some(Bytes::from_static(b"hello")));
}

impl Transport {
    /// Where the link's protocol check stands.
    pub(crate) const fn check(&self) -> Option<ProtocolCheck> {
        self.check
    }

    /// Sets a check back to waiting, as if the peer's hashes had not come.
    pub(crate) const fn wait_again(&mut self) {
        self.check = Some(ProtocolCheck::Waiting);
    }
}
