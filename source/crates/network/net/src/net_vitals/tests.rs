use campfire_log::LogLine;
use campfire_log::internals::capture;
use campfire_net_channels::{ChannelSent, ChannelsSection};
use campfire_vitals::PeakSummary;

use super::*;

/// Of three links, the second's send budget peaked past three quarters of its 1,000 bytes and
/// the third's receive budget at them: the one past them logs `BoundNear`, the one at them
/// none, and a link with no channels none.
#[test]
fn a_link_whose_budget_neared_its_bound_logs_it() {
    let link = |send, receive| LinkSection {
        channels: Some(ChannelsSection {
            send_budget: PeakSummary {
                peak: send,
                bound: 1_000,
            },
            receive_budget: PeakSummary {
                peak: receive,
                bound: 1_000,
            },
            ..ChannelsSection::default()
        }),
        ..LinkSection::default()
    };
    let links = [LinkSection::default(), link(751, 0), link(0, 750)];
    let lines = capture(|| NetVitals::log_bounds_near(&links));
    let read: Vec<_> = (lines.iter())
        .map(|line| LogLine::parse(line).unwrap().read::<BoundNear>().unwrap())
        .collect();
    assert_eq!(
        read,
        [Some(BoundNear {
            bound: Bound::LinkSend { link: 1 },
            peak: 751,
            limit: 1_000,
        })]
    );
}

/// A sample cloned into the ring's slot of an earlier one of its shape takes the slot's
/// buffers: its links' and each link's senders', which keep their place.
#[test]
fn a_clone_into_a_slot_keeps_its_buffers() {
    let sender = |messages| ChannelSent {
        name: "a channel".into(),
        messages,
        ..ChannelSent::default()
    };
    let sample = |messages| NetSection {
        endpoints: Vec::new(),
        replication: Vec::new(),
        links: vec![LinkSection {
            channels: Some(ChannelsSection {
                senders: vec![sender(messages), sender(messages + 1)],
                ..ChannelsSection::default()
            }),
            ..LinkSection::default()
        }],
    };
    let senders = |section: &NetSection| {
        let channels = section.links[0].channels.as_ref().unwrap();
        channels.senders.as_ptr()
    };
    let mut slot = sample(1);
    let held = (slot.links.as_ptr(), senders(&slot));
    let next = sample(5);
    slot.clone_from(&next);
    assert_eq!(slot, next);
    assert_eq!((slot.links.as_ptr(), senders(&slot)), held);
}
