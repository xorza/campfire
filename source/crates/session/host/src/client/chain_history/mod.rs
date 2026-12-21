use std::collections::VecDeque;
use std::num::{NonZeroU32, NonZeroU64, NonZeroUsize};

use campfire_protocol::{InputChain, InputHash, InputRules, InputSeq};

use crate::error::HeadAt;

/// The heads of the player's chain over its newest `most` inputs at most, by seq: where the chain
/// stood before them, and the head after each. A client that joins again finds where the log's
/// copy of its chain stands in its own, and cuts the inputs after it; a receipt forgets the heads
/// it confirms, and the window the rest past `most`, as a server that gives no receipt would
/// grow it for the session (08-sessions.md, A client keeps a window of its chain).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ChainHistory {
    /// The seq of the first input after `base`.
    first_seq: InputSeq,
    /// Where the server's word put the chain: where it stood as the history started, or the seq
    /// after a receipt's; `first_seq` until the window moves past it.
    confirmed_seq: InputSeq,
    base: InputHash,
    heads: VecDeque<InputHash>,
    most: NonZeroUsize,
}

impl ChainHistory {
    /// The seconds of inputs the window holds, at the most inputs the terms let a player send.
    const WINDOW_S: u64 = 60;

    /// The most heads of a session whose terms limit its inputs by `inputs`, at `tick_hz`: its
    /// most inputs in `WINDOW_S`, one at least, as a session of none still notes its base.
    pub(crate) fn window(inputs: &InputRules, tick_hz: NonZeroU32) -> NonZeroUsize {
        let most = u64::from(inputs.max_per_tick)
            .saturating_mul(NonZeroU64::from(tick_hz).get())
            .saturating_mul(Self::WINDOW_S);
        NonZeroUsize::new(usize::try_from(most).unwrap_or(usize::MAX)).unwrap_or(NonZeroUsize::MIN)
    }

    /// The history of `chain` from where it stands, of its newest `most` heads at most.
    pub(crate) const fn of(chain: &InputChain, most: NonZeroUsize) -> Self {
        Self {
            first_seq: chain.next_seq(),
            confirmed_seq: chain.next_seq(),
            base: chain.head(),
            heads: VecDeque::new(),
            most,
        }
    }

    /// The seq of the input after the last it holds.
    pub(crate) fn next_seq(&self) -> InputSeq {
        self.first_seq
            .plus(u64::try_from(self.heads.len()).expect("a history fits u64"))
    }

    /// Notes the head after the chain's next input; at `most`, the oldest becomes the base.
    pub(crate) fn push(&mut self, head: InputHash) {
        if self.heads.len() == self.most.get() {
            self.base = self.heads.pop_front().expect("a full window holds a head");
            self.first_seq = self.first_seq.next();
        }
        self.heads.push_back(head);
    }

    /// The head after the chain's first `next_seq` inputs: `Confirmed` before the server's word,
    /// `Forgotten` before the window, `Ahead` past what it holds.
    pub(crate) fn head_at(&self, next_seq: InputSeq) -> Result<InputHash, HeadAt> {
        if next_seq < self.confirmed_seq {
            return Err(HeadAt::Confirmed);
        }
        let after = next_seq.since(self.first_seq).ok_or(HeadAt::Forgotten)?;
        match usize::try_from(after).map_err(|_| HeadAt::Ahead)? {
            0 => Ok(self.base),
            after => self.heads.get(after - 1).copied().ok_or(HeadAt::Ahead),
        }
    }

    /// Forgets the heads before the one after the chain's first `next_seq` inputs, which it
    /// must hold: a receipt confirms the server holds those inputs durably.
    pub(crate) fn forget_before(&mut self, next_seq: InputSeq) {
        let base = self
            .head_at(next_seq)
            .expect("a receipt within the history");
        self.heads.drain(..self.kept_to(next_seq));
        self.first_seq = next_seq;
        self.confirmed_seq = next_seq;
        self.base = base;
    }

    /// Drops the heads after the chain's first `next_seq` inputs, which it must hold; how many it
    /// drops.
    pub(crate) fn cut(&mut self, next_seq: InputSeq) -> u64 {
        assert!(self.head_at(next_seq).is_ok(), "a cut within the history");
        let keep = self.kept_to(next_seq);
        let dropped = self.heads.len() - keep;
        self.heads.truncate(keep);
        u64::try_from(dropped).expect("a count fits u64")
    }

    /// How many of its heads are of the chain's first `next_seq` inputs, which it holds.
    fn kept_to(&self, next_seq: InputSeq) -> usize {
        let kept = next_seq.since(self.first_seq);
        usize::try_from(kept.expect("a seq within the history")).expect("a history fits memory")
    }
}

#[cfg(test)]
mod tests;
