use bevy::prelude::*;
use campfire_net_connection::Connected;
use campfire_net_messages::internals::SeqMessage;
use campfire_net_messages::{MessageReceiver, MessageSender};
use campfire_net_transport::internals::{
    Channel1, ChannelOrderedReliable, ChannelSequencedReliable, ChannelSequencedUnreliable,
    ChannelUnorderedReliable,
};

use crate::scenario::guarantee::Guarantee;

/// The guarantee of each channel the scenarios send on, by the `channel` index of a
/// [`SeqMessage`].
pub(crate) const CHANNELS: [(&str, Guarantee); 5] = [
    ("UnorderedUnreliable", Guarantee::AtMostOnce),
    ("SequencedUnreliable", Guarantee::Increasing),
    ("UnorderedReliable", Guarantee::ExactlyOnce),
    ("SequencedReliable", Guarantee::IncreasingWithNewest),
    ("OrderedReliable", Guarantee::ExactlyOnceInOrder),
];

/// The padding of a long message: past a packet's budget at the largest MTU a scenario gives a
/// link, so it goes in two fragments there and in five at the smallest.
const LONG_PADDING: usize = 2500;

/// One end's numbered messages: while `sending`, one on each channel every frame, and what
/// arrived from the other end.
#[derive(Component, Debug, Default)]
pub(crate) struct MessageLog {
    pub(crate) sending: bool,
    pub(crate) sent: [Vec<u32>; 5],
    pub(crate) received: [Vec<u32>; 5],
    /// How many messages of each channel it had sent as the network healed, so the ones sent
    /// after it are known.
    pub(crate) sent_at_heal: [usize; 5],
    /// The messages that arrived with another padding than the one their number is sent with.
    damaged: usize,
}

impl MessageLog {
    /// A log that sends from its first frame.
    pub(crate) fn started() -> Self {
        Self {
            sending: true,
            ..Self::default()
        }
    }

    /// The padding message `seq` of `channel` goes with: none, but each 128th message of a
    /// reliable channel from the 16th, which is long, three of each channel in a run's 3 s of
    /// faults at one frame each 10 ms.
    fn padding_len(channel: usize, seq: u32) -> usize {
        let reliable = !matches!(
            CHANNELS[channel].1,
            Guarantee::AtMostOnce | Guarantee::Increasing
        );
        if reliable && seq % 128 == 16 {
            LONG_PADDING
        } else {
            0
        }
    }

    pub(crate) fn send(
        mut ends: Query<'_, '_, (Entity, &mut Self), With<Connected>>,
        mut sender: MessageSender<'_, '_>,
    ) {
        for (end, mut log) in &mut ends {
            if !log.sending {
                continue;
            }
            for (channel, sent) in log.sent.iter_mut().enumerate() {
                let seq = u32::try_from(sent.len()).unwrap();
                let message = SeqMessage {
                    channel: u8::try_from(channel).unwrap(),
                    seq,
                    padding: vec![seq.to_le_bytes()[0]; Self::padding_len(channel, seq)],
                };
                match channel {
                    0 => sender.send::<_, Channel1>(&message, [end]),
                    1 => sender.send::<_, ChannelSequencedUnreliable>(&message, [end]),
                    2 => sender.send::<_, ChannelUnorderedReliable>(&message, [end]),
                    3 => sender.send::<_, ChannelSequencedReliable>(&message, [end]),
                    4 => sender.send::<_, ChannelOrderedReliable>(&message, [end]),
                    _ => unreachable!("CHANNELS holds five channels"),
                }
                sent.push(seq);
            }
        }
    }

    pub(crate) fn receive(mut ends: Query<'_, '_, (&mut Self, &mut MessageReceiver<SeqMessage>)>) {
        for (mut log, mut receiver) in &mut ends {
            for message in receiver.receive() {
                let channel = usize::from(message.channel);
                let fill = message.seq.to_le_bytes()[0];
                let whole = message.padding.len() == Self::padding_len(channel, message.seq)
                    && message.padding.iter().all(|&byte| byte == fill);
                log.damaged += usize::from(!whole);
                log.received[channel].push(message.seq);
            }
        }
    }

    /// Checks what `peer` received from this end: each channel's guarantee, each message whole,
    /// and on every channel a message this end sent after the heal, so a channel the faults
    /// latched shut does not pass for one that only lost.
    pub(crate) fn check_sent_to(&self, peer: &Self, failures: &mut Vec<String>, label: &str) {
        for (channel, (name, guarantee)) in CHANNELS.iter().enumerate() {
            let received = &peer.received[channel];
            if let Err(failure) = guarantee.check(&self.sent[channel], received) {
                failures.push(format!("{label} {name}: {failure}"));
            }
            let healed = self.sent_at_heal[channel];
            if !received
                .iter()
                .any(|&seq| usize::try_from(seq).unwrap() >= healed)
            {
                failures.push(format!(
                    "{label} {name}: none of the {} messages sent after the heal arrived",
                    self.sent[channel].len() - healed
                ));
            }
        }
        if peer.damaged != 0 {
            failures.push(format!(
                "{label}: {} messages arrived damaged",
                peer.damaged
            ));
        }
    }

    /// Notes the network healed: what each channel sends from now was sent after it.
    pub(crate) fn heal(&mut self) {
        self.sent_at_heal = self.sent.each_ref().map(Vec::len);
    }
}

mod tests {
    use super::*;

    /// Each reliable channel's 16th, 144th and 272nd message is long, and no other of a run's
    /// 350 a channel; an unreliable channel's are all short.
    #[test]
    fn a_reliable_channel_sends_three_long_messages_in_a_run() {
        for (channel, long) in [(0, false), (1, false), (2, true), (3, true), (4, true)] {
            let lens: Vec<u32> = (0..350)
                .filter(|&seq| MessageLog::padding_len(channel, seq) != 0)
                .collect();
            let expected: &[u32] = if long { &[16, 144, 272] } else { &[] };
            assert_eq!(lens, expected, "channel {channel}");
            assert!(
                lens.iter()
                    .all(|&seq| MessageLog::padding_len(channel, seq) == 2500)
            );
        }
    }

    /// A channel passes with a message sent after the heal, and fails with none, or with a
    /// damaged message.
    #[test]
    fn a_channel_must_deliver_after_the_heal_and_whole() {
        let sent = || MessageLog {
            sent: [(); 5].map(|()| vec![0, 1, 2, 3]),
            sent_at_heal: [3; 5],
            ..MessageLog::default()
        };
        let received = |seqs: &[u32], damaged| MessageLog {
            received: [(); 5].map(|()| seqs.to_vec()),
            damaged,
            ..MessageLog::default()
        };
        let failures = |peer: &MessageLog| {
            let mut failures = Vec::new();
            sent().check_sent_to(peer, &mut failures, "a to b");
            failures
        };
        assert_eq!(failures(&received(&[0, 1, 2, 3], 0)), Vec::<String>::new());
        // The unreliable channels may lose all but one sent after the heal.
        let lossy = MessageLog {
            received: [
                vec![3],
                vec![3],
                vec![0, 1, 2, 3],
                vec![3],
                vec![0, 1, 2, 3],
            ],
            ..MessageLog::default()
        };
        assert_eq!(failures(&lossy), Vec::<String>::new());
        let shut = MessageLog {
            received: [
                vec![2],
                vec![0, 2],
                vec![0, 1, 2, 3],
                vec![3],
                vec![0, 1, 2, 3],
            ],
            ..MessageLog::default()
        };
        assert_eq!(
            failures(&shut),
            [
                "a to b UnorderedUnreliable: none of the 1 messages sent after the heal arrived",
                "a to b SequencedUnreliable: none of the 1 messages sent after the heal arrived",
            ]
        );
        assert_eq!(
            failures(&received(&[0, 1, 2, 3], 2)),
            ["a to b: 2 messages arrived damaged"]
        );
    }
}
