use campfire_net_bytes::VarInt;
use campfire_net_core::Ticked;

use super::*;
use crate::channel_setup::DEFAULT_MAX_MESSAGE_LEN;
use crate::fragment_count::FragmentCount;
use crate::fragment_index::FragmentIndex;
use crate::fragmented_message::FragmentedMessage;
use crate::packet::FRAGMENT_LEN;

/// The fragments of `bytes` at `fragment_len`.
fn split(id: MessageId, bytes: Bytes, fragment_len: usize) -> Vec<FragmentBody> {
    FragmentedMessage::split(id, bytes, fragment_len).fragment_body()
}

const CX: FragmentCx = FragmentCx {
    expiry: PartialExpiry::Never,
    max_message_len: DEFAULT_MAX_MESSAGE_LEN,
    reservation: Reservation::Limited,
};

/// A receiver with the budget its partials are charged to, of room to spare.
#[derive(Debug)]
struct Reassembly {
    receiver: FragmentReceiver,
    budget: ReceiveBudget,
}

impl Reassembly {
    fn new() -> Self {
        Self {
            receiver: FragmentReceiver::new(),
            budget: ReceiveBudget::new(usize::MAX),
        }
    }
}

/// Receives `fragment`, returning the completed message, if any, whose charge goes back.
fn receive(
    reassembly: &mut Reassembly,
    fragment: FragmentBody,
    tick: NetTick,
    cx: &FragmentCx,
) -> Result<Option<Ticked<Bytes>>> {
    let Reassembly { receiver, budget } = reassembly;
    Ok(
        match receiver.receive_fragment(fragment, tick, cx, budget)? {
            FragmentOutcome::Complete {
                tick,
                bytes,
                charge,
            } => {
                budget.release(charge);
                Some(Ticked::new(tick, bytes))
            }
            FragmentOutcome::Pending => None,
            FragmentOutcome::OverBudget => unreachable!("the budget is unbounded"),
        },
    )
}

#[test]
fn fragments_out_of_order_rebuild_the_message() -> Result<()> {
    let mut receiver = Reassembly::new();
    let message_len = FRAGMENT_LEN * 3 / 2;
    let message_bytes = Bytes::from(vec![1u8; message_len]);
    let fragments = split(MessageId(0), message_bytes.clone(), FRAGMENT_LEN);

    assert_eq!(
        receive(&mut receiver, fragments[1].clone(), NetTick::new(1), &CX)?,
        None
    );
    assert_eq!(
        receive(&mut receiver, fragments[0].clone(), NetTick::new(0), &CX)?,
        Some(Ticked::new(NetTick::new(1), message_bytes))
    );
    Ok(())
}

/// The receiver is never told the sender's fragment size, which here is smaller than, equal to
/// and larger than the default. Every message is `2 * fragment_len + 26` bytes, so it splits
/// into fragments of `fragment_len`, `fragment_len` and 26 bytes, received in every order.
#[test]
fn fragments_of_any_sender_fragment_len_reassemble_in_any_order() -> Result<()> {
    const ORDERS: [[usize; 3]; 6] = [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ];
    for fragment_len in [37, FRAGMENT_LEN, 2 * FRAGMENT_LEN] {
        // Every byte differs from its neighbours, so a fragment written at a wrong offset
        // changes the message.
        let message_bytes: Bytes = (0..2 * fragment_len + 26)
            .map(|i| (i % 251) as u8)
            .collect::<Vec<u8>>()
            .into();
        let fragments = split(MessageId(4), message_bytes.clone(), fragment_len);
        assert_eq!(
            fragments
                .iter()
                .map(|fragment| fragment.bytes.len())
                .collect::<Vec<_>>(),
            [fragment_len, fragment_len, 26]
        );

        for order in ORDERS {
            let mut receiver = Reassembly::new();
            let mut result = None;
            for index in order {
                assert_eq!(result, None, "size {fragment_len}, order {order:?}");
                result = receive(
                    &mut receiver,
                    fragments[index].clone(),
                    NetTick::new(index as u32),
                    &CX,
                )?;
            }
            assert_eq!(
                result,
                Some(Ticked::new(
                    NetTick::new(order[0] as u32),
                    message_bytes.clone()
                )),
                "size {fragment_len}, order {order:?}"
            );
            assert_eq!(receiver.budget.held(), 0, "order {order:?}");
            // The message owns its bytes and no more, where its buffer had room for a final
            // fragment of `fragment_len`.
            let owned = bytes::BytesMut::from(result.unwrap().value);
            assert_eq!(owned.capacity(), message_bytes.len(), "order {order:?}");
        }
    }
    Ok(())
}

/// Feeds hand-made fragments of a message with `count` fragments, given as
/// `(fragment index, byte count)`, and returns the result of the last one.
fn receive_fragments(count: u64, fragments: &[(u64, usize)]) -> Result<Option<Ticked<Bytes>>> {
    receive_bounded_fragments(count, DEFAULT_MAX_MESSAGE_LEN, fragments)
}

fn receive_bounded_fragments(
    count: u64,
    max_message_len: usize,
    fragments: &[(u64, usize)],
) -> Result<Option<Ticked<Bytes>>> {
    let cx = FragmentCx {
        max_message_len,
        ..CX
    };
    let mut receiver = Reassembly::new();
    let mut result = Ok(None);
    for &(index, len) in fragments {
        assert!(matches!(result, Ok(None)), "{fragments:?}: {result:?}");
        let fragment = FragmentBody {
            message_id: MessageId(9),
            fragment_index: FragmentIndex(VarInt::try_from(index).unwrap()),
            fragments: FragmentCount(VarInt::try_from(count).unwrap()),
            bytes: Bytes::from(vec![index as u8; len]),
        };
        result = receive(&mut receiver, fragment, NetTick::new(0), &cx);
    }
    result
}

/// With a 100-byte limit: 101 fragments can not fit before any size is known, nor can 2^62 - 1
/// (the count that aborted the process); three fragments of 50 bytes describe at least
/// 2 * 50 + 1 = 101 bytes, and a final fragment of 99 bytes at least 2 + 99 = 101; three of 49
/// bytes fit. A final fragment after the size is known makes the message 2 * 49 + 3 = 101
/// bytes, as it does when it comes first, where one of 2 bytes completes the 100.
#[test]
fn fragments_of_a_message_above_the_limit_are_refused() {
    assert!(matches!(
        receive_bounded_fragments(101, 100, &[(0, 1)]),
        Err(ReceiveError::FragmentCountTooLarge {
            fragments: 101,
            max_message_len: 100
        })
    ));
    assert!(matches!(
        receive_bounded_fragments((1 << 62) - 1, 100, &[(5, 1)]),
        Err(ReceiveError::FragmentCountTooLarge { .. })
    ));
    assert!(matches!(
        receive_bounded_fragments(3, 100, &[(0, 50)]),
        Err(ReceiveError::MessageTooLarge {
            min_len: 101,
            max_message_len: 100
        })
    ));
    assert!(matches!(
        receive_bounded_fragments(3, 100, &[(2, 99)]),
        Err(ReceiveError::MessageTooLarge {
            min_len: 101,
            max_message_len: 100
        })
    ));
    // No sender splits a message into more than 16,383 fragments, whatever the size limit.
    assert!(matches!(
        receive_bounded_fragments(16_384, usize::MAX, &[(0, 1)]),
        Err(ReceiveError::FragmentCountTooLarge {
            fragments: 16_384,
            ..
        })
    ));
    for late_final in [&[(0, 49), (1, 49), (2, 3)][..], &[(2, 3), (0, 49)]] {
        assert!(matches!(
            receive_bounded_fragments(3, 100, late_final),
            Err(ReceiveError::MessageTooLarge {
                min_len: 101,
                max_message_len: 100
            })
        ));
    }
    let message = receive_bounded_fragments(3, 100, &[(0, 49), (2, 1), (1, 49)]).unwrap();
    assert_eq!(message.unwrap().value.len(), 99);
    let message = receive_bounded_fragments(3, 100, &[(0, 49), (1, 49), (2, 2)]).unwrap();
    assert_eq!(message.unwrap().value.len(), 100);
}

/// 130 one-byte fragments span three words of receipts; repeats of 63, 64 and 128 change
/// nothing, and the final fragment completes the message with every byte at its index.
#[test]
fn the_receipts_of_a_message_span_several_words() {
    let mut fragments = (0..129).map(|index| (index, 1)).collect::<Vec<_>>();
    fragments.extend([(63, 1), (64, 1), (128, 1), (129, 1)]);
    let message = receive_fragments(130, &fragments).unwrap().unwrap().value;
    assert_eq!(message, (0..130_u8).collect::<Vec<_>>());
}

#[test]
fn fragment_sizes_must_match_the_first_non_final_fragment() {
    assert!(matches!(
        receive_fragments(3, &[(0, 37), (1, 36)]),
        Err(ReceiveError::InvalidNonFinalFragmentLen {
            actual: 36,
            expected: 37
        })
    ));
    assert!(matches!(
        receive_fragments(3, &[(1, 37), (0, 38)]),
        Err(ReceiveError::InvalidNonFinalFragmentLen {
            actual: 38,
            expected: 37
        })
    ));
    assert!(matches!(
        receive_fragments(3, &[(0, 37), (2, 38)]),
        Err(ReceiveError::InvalidFinalFragmentLen {
            actual: 38,
            max: 37
        })
    ));
    // The final fragment arrives before the size is known, so the first non-final fragment
    // rejects it.
    assert!(matches!(
        receive_fragments(3, &[(2, 38), (0, 37)]),
        Err(ReceiveError::InvalidFinalFragmentLen {
            actual: 38,
            max: 37
        })
    ));

    // A final fragment equal to the fragment size: 37 + 37 + 37 = 111 bytes.
    let complete = |result: Result<Option<Ticked<Bytes>>>| result.unwrap().unwrap().value.len();
    assert_eq!(
        complete(receive_fragments(3, &[(2, 37), (1, 37), (0, 37)])),
        111
    );
}

/// Each malformed fragment is refused with its own error, and opens no partial: a count of 0
/// or of 1, which no sender writes, as a message that fits one fragment goes whole, an index at
/// the count, a count that changes within a message, and an empty fragment, final or not.
#[test]
fn malformed_fragments_are_refused_with_their_error() {
    let fragment = |index: u64, count: u64, len| FragmentBody {
        message_id: MessageId(0),
        fragment_index: FragmentIndex(VarInt::try_from(index).unwrap()),
        fragments: FragmentCount(VarInt::try_from(count).unwrap()),
        bytes: Bytes::from(vec![7; len]),
    };
    let cases: [(&[FragmentBody], ReceiveError); 6] = [
        (
            &[fragment(0, 0, 4)],
            ReceiveError::InvalidFragmentCount { fragments: 0 },
        ),
        (
            &[fragment(0, 1, 4)],
            ReceiveError::InvalidFragmentCount { fragments: 1 },
        ),
        (
            &[fragment(2, 2, 4)],
            ReceiveError::InvalidFragmentIndex {
                fragment_index: 2,
                fragments: 2,
            },
        ),
        (
            &[fragment(1, 3, 4), fragment(0, 2, 4)],
            ReceiveError::FragmentCountMismatch {
                expected: 3,
                actual: 2,
            },
        ),
        (&[fragment(0, 3, 0)], ReceiveError::EmptyFragment),
        (&[fragment(2, 3, 0)], ReceiveError::EmptyFragment),
    ];
    for (fragments, expected) in cases {
        let mut receiver = Reassembly::new();
        let (last, first) = fragments.split_last().unwrap();
        for fragment in first {
            let pending = receive(&mut receiver, fragment.clone(), NetTick::new(0), &CX);
            assert_eq!(pending, Ok(None));
        }
        assert_eq!(
            receive(&mut receiver, last.clone(), NetTick::new(0), &CX),
            Err(expected)
        );
        if first.is_empty() {
            assert_eq!(
                (receiver.receiver.partial_len(), receiver.budget.held()),
                (0, 0),
                "{expected:?}"
            );
        }
    }
}

/// A discard keeps the half of the id space from the newest on and drops the half before it, on
/// either side of the wrap: of 5, 10, 20, 32777 and 32778 before 10, it keeps 10, 20 and 32777, the
/// last 32767 past 10; of 5, 40000, 65530, 65534 and 65535 before 65534, it keeps 65534, 65535
/// and 5, which wrapped past it, and the charges of the dropped leave what is held.
#[test]
fn a_discard_drops_the_half_before_the_newest_across_the_wrap() {
    let kept = |ids: &[u16], newest: u16| {
        let mut receiver = FragmentReceiver::new();
        let mut budget = ReceiveBudget::new(usize::MAX);
        for &id in ids {
            let mut constructor = FragmentConstructor::new(NetTick::new(0), 2);
            constructor.charge = budget.reserve(Reservation::Limited, 3).unwrap();
            receiver.fragment_messages.insert(id, constructor);
        }
        receiver.discard_older_than(MessageId(newest), &mut budget);
        let kept: Vec<u16> = receiver.fragment_messages.keys().copied().collect();
        assert_eq!(budget.held(), 3 * kept.len());
        kept
    };
    assert_eq!(kept(&[5, 10, 20, 32777, 32778], 10), [10, 20, 32777]);
    assert_eq!(
        kept(&[5, 40000, 65530, 65534, 65535], 65534),
        [5, 65534, 65535]
    );
}
