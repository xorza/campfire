use campfire_common::{PlayerSlot, Tick};

use super::*;

#[test]
fn a_history_gives_each_head_it_holds_and_cuts_to_one() {
    // From a chain that holds 2 inputs already: seq 2 links to its head, and the history
    // notes the heads after seq 2, 3 and 4; seq 1 is before where it started.
    let mut chain = InputChain::new(PlayerSlot::new(1), InputHash::new([1; 32]));
    chain.extend(Tick::new(0), b"a");
    chain.extend(Tick::new(0), b"b");
    let mut history = ChainHistory::of(&chain, NonZeroUsize::new(8).unwrap());
    let mut heads = vec![chain.head()];
    for payload in [b"c", b"d", b"e"] {
        chain.extend(Tick::new(1), payload);
        history.push(chain.head());
        heads.push(chain.head());
    }
    assert_eq!(
        [1, 2, 3, 4, 5, 6].map(|next_seq| history.head_at(InputSeq::new(next_seq))),
        [
            Err(HeadAt::Confirmed),
            Ok(heads[0]),
            Ok(heads[1]),
            Ok(heads[2]),
            Ok(heads[3]),
            Err(HeadAt::Ahead)
        ]
    );
    // The log holds 3 of the 5: the two after it go.
    assert_eq!(history.cut(InputSeq::new(3)), 2);
    assert_eq!(history.head_at(InputSeq::new(3)), Ok(heads[1]));
    assert_eq!(history.head_at(InputSeq::new(4)), Err(HeadAt::Ahead));
    assert_eq!(history.cut(InputSeq::new(2)), 1);
    assert_eq!(history.cut(InputSeq::new(2)), 0);
    // Two inputs again, then a receipt for the first, seq 2: the history holds from 3 on.
    history.push(heads[1]);
    history.push(heads[2]);
    history.forget_before(InputSeq::new(3));
    assert_eq!(history.head_at(InputSeq::new(2)), Err(HeadAt::Confirmed));
    assert_eq!(history.head_at(InputSeq::new(3)), Ok(heads[1]));
    assert_eq!(history.head_at(InputSeq::new(4)), Ok(heads[2]));
    assert_eq!(history.head_at(InputSeq::new(5)), Err(HeadAt::Ahead));
}

#[test]
fn a_history_keeps_its_newest_heads_past_its_window() {
    // A window of 4, over a new chain: of the heads h1 to h6 after its first 6 inputs, it keeps
    // h3 to h6, with h2 its base, so seqs 2 to 6 give h2 to h6.
    let mut chain = InputChain::new(PlayerSlot::new(1), InputHash::new([1; 32]));
    let mut history = ChainHistory::of(&chain, NonZeroUsize::new(4).unwrap());
    let mut heads = vec![chain.head()];
    for payload in [b"a", b"b", b"c", b"d", b"e", b"f"] {
        chain.extend(Tick::new(0), payload);
        history.push(chain.head());
        heads.push(chain.head());
    }
    assert_eq!(history.next_seq(), InputSeq::new(6));
    assert_eq!(
        [1, 2, 3, 4, 5, 6, 7].map(|next_seq| history.head_at(InputSeq::new(next_seq))),
        [
            Err(HeadAt::Forgotten),
            Ok(heads[2]),
            Ok(heads[3]),
            Ok(heads[4]),
            Ok(heads[5]),
            Ok(heads[6]),
            Err(HeadAt::Ahead)
        ]
    );
    // A cut to seq 5 drops one, and the window fills from there again.
    assert_eq!(history.cut(InputSeq::new(5)), 1);
    history.push(heads[6]);
    assert_eq!(history.head_at(InputSeq::new(2)), Ok(heads[2]));
    // A receipt of seq 3 leaves h4 the base and h5, h6; three more heads pass the window, which
    // lets h4 go and leaves h5 the base: seq 3 is before the receipt, seq 4 before the window.
    history.forget_before(InputSeq::new(4));
    for byte in [7, 8, 9] {
        history.push(InputHash::new([byte; 32]));
    }
    assert_eq!(
        [3, 4, 5, 9].map(|next_seq| history.head_at(InputSeq::new(next_seq))),
        [
            Err(HeadAt::Confirmed),
            Err(HeadAt::Forgotten),
            Ok(heads[5]),
            Ok(InputHash::new([9; 32]))
        ]
    );
    // The window of a session's terms: 4 inputs a tick at 30 Hz for 60 s, 7,200; of a session of
    // no input, 1; of terms whose product passes a u64, the most a usize counts.
    let window = |max_per_tick, hz| {
        let inputs = InputRules {
            max_per_tick,
            ..InputRules::LAN
        };
        ChainHistory::window(&inputs, NonZeroU32::new(hz).unwrap()).get()
    };
    assert_eq!(window(4, 30), 7200);
    assert_eq!(window(1, 60), 3600);
    assert_eq!(window(0, 30), 1);
    assert_eq!(window(u32::MAX, u32::MAX), usize::MAX);
}
