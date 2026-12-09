use std::ops::Range;

use bevy_ecs::resource::Resource;
use campfire_common::Tick;
use campfire_protocol::InputSeq;

use crate::events::input_ack_refused::InputAckRefused;

/// The inputs the player sent, to predict with again after a rollback, each in the tick it takes
/// effect in: from the oldest a rollback can reach on. Inputs are kept in the order of their seq,
/// and their ticks never decrease, so a tick's inputs are one run, and their payloads sit end to
/// end in one buffer.
#[derive(Resource, Debug, Default)]
pub struct SentInputs {
    inputs: Vec<SentInput>,
    payloads: Vec<u8>,
    /// The body of the order being written, kept so no order allocates.
    body: Vec<u8>,
    /// The seqs sent that the server has not acknowledged, which it may hold still to apply
    /// whether or not the client still keeps them.
    unacknowledged: Range<InputSeq>,
}

#[derive(Debug)]
struct SentInput {
    seq: InputSeq,
    stamp: Tick,
    /// The tick it takes effect in, as the server acknowledged it, or as the client expects it
    /// to: its stamp, or later, behind the input before it, as the server applies a player's
    /// inputs in order.
    tick: Tick,
    landing: Landing,
    payload: Range<usize>,
}

/// What the client knows of where an input takes effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Landing {
    /// The server has not acknowledged it yet.
    Expected,
    /// The server applies it in its `tick`.
    Applied,
    /// The server logged it early, and it never takes effect.
    Never,
}

#[expect(
    clippy::len_without_is_empty,
    reason = "the client reads the count to number what it sends, never whether it holds any"
)]
impl SentInputs {
    /// How many inputs it holds.
    pub const fn len(&self) -> usize {
        self.inputs.len()
    }

    /// How many of the inputs sent the server may hold still to apply, of a server whose last tick
    /// the client knows is `server`: those it has not acknowledged, and those it applies in
    /// `server` or later. The server's next tick is past `server`, so it holds no more.
    pub fn pending(&self, server: Tick) -> usize {
        let Range { start, end } = self.unacknowledged;
        let unacknowledged = end.since(start).expect("a range's end after its start");
        let ahead = self.inputs.partition_point(|input| input.tick < server);
        let applied = self.inputs[ahead..]
            .iter()
            .filter(|input| input.landing == Landing::Applied)
            .count();
        usize::try_from(unacknowledged).expect("a count fits usize") + applied
    }

    /// The payloads that take effect in `tick`.
    pub fn at(&self, tick: Tick) -> impl Iterator<Item = &[u8]> {
        let start = self.inputs.partition_point(|input| input.tick < tick);
        self.inputs[start..]
            .iter()
            .take_while(move |input| input.tick == tick)
            .filter(|input| input.landing != Landing::Never)
            .map(|input| &self.payloads[input.payload.clone()])
    }

    /// The payloads of the inputs from the `first` on.
    pub fn since(&self, first: usize) -> impl ExactSizeIterator<Item = &[u8]> + Clone {
        self.inputs[first..]
            .iter()
            .map(|input| &self.payloads[input.payload.clone()])
    }

    /// Keeps the payload `write` appends, with a body buffer it may use, as the input of `seq`
    /// stamped `stamp`. The payload holds `max_payload_len` bytes at most, as the terms the client
    /// joined hold every input the engine makes (05-protocol-spec.md, A session's terms hold every
    /// input): a longer one is a logic error, which the server would refuse and end the link for.
    pub fn push(
        &mut self,
        seq: InputSeq,
        stamp: Tick,
        max_payload_len: u32,
        write: impl FnOnce(&mut Vec<u8>, &mut Vec<u8>),
    ) {
        let last = self.inputs.last();
        debug_assert!(
            last.is_none_or(|last| last.stamp <= stamp && last.seq.next() == seq),
            "seqs follow each other, and stamps never decrease"
        );
        let tick = last.map_or(stamp, |last| last.tick.max(stamp));
        if self.unacknowledged.is_empty() {
            self.unacknowledged = seq..seq;
        }
        debug_assert_eq!(self.unacknowledged.end, seq, "seqs follow each other");
        self.unacknowledged.end = seq.next();
        let start = self.payloads.len();
        write(&mut self.body, &mut self.payloads);
        let len = self.payloads.len() - start;
        assert!(
            u32::try_from(len).is_ok_and(|len| len <= max_payload_len),
            "an input of {len} bytes passes the session's {max_payload_len}"
        );
        self.inputs.push(SentInput {
            seq,
            stamp,
            tick,
            landing: Landing::Expected,
            payload: start..self.payloads.len(),
        });
    }

    /// Takes the server's word on where the inputs from seq `first` on take effect, each in the
    /// tick `applied` gives, or never; and expects each input it has not acknowledged yet behind
    /// them. An input the client no longer keeps, or never sent, is passed over. An ack that
    /// places an input before one ahead of it, the ticks of the kept inputs then out of order, is
    /// refused, the inputs as they were.
    pub fn acknowledge(
        &mut self,
        first: InputSeq,
        applied: &[Option<Tick>],
    ) -> Result<(), InputAckRefused> {
        if !self.keeps_order(first, applied) {
            return Err(InputAckRefused { first });
        }
        let acknowledged = first.plus(u64::try_from(applied.len()).expect("a count fits u64"));
        self.unacknowledged.start =
            acknowledged.clamp(self.unacknowledged.start, self.unacknowledged.end);
        let Some(oldest) = self.inputs.first().map(|input| input.seq) else {
            return Ok(());
        };
        let mut changed = self.inputs.len();
        for (after, &tick) in (0..).zip(applied) {
            let kept = first.plus(after).since(oldest);
            let Some(at) = kept.and_then(|at| usize::try_from(at).ok()) else {
                continue;
            };
            let Some(input) = self.inputs.get_mut(at) else {
                break;
            };
            input.landing = match tick {
                Some(tick) => {
                    input.tick = tick;
                    Landing::Applied
                }
                None => Landing::Never,
            };
            changed = changed.min(at);
        }
        let mut previous = changed.checked_sub(1).map(|at| self.inputs[at].tick);
        for input in &mut self.inputs[changed..] {
            let behind = previous.map_or(input.stamp, |previous| previous.max(input.stamp));
            input.tick = match input.landing {
                Landing::Applied => input.tick,
                Landing::Expected => behind,
                Landing::Never => previous.unwrap_or(input.stamp),
            };
            previous = Some(input.tick);
        }
        Ok(())
    }

    /// Whether the kept inputs' applied ticks stay in order once the ack from seq `first` of
    /// `applied` places its own.
    fn keeps_order(&self, first: InputSeq, applied: &[Option<Tick>]) -> bool {
        let mut previous = None;
        for input in &self.inputs {
            let acked = input
                .seq
                .since(first)
                .and_then(|at| usize::try_from(at).ok())
                .and_then(|at| applied.get(at));
            let tick = match acked {
                Some(&tick) => tick,
                None => (input.landing == Landing::Applied).then_some(input.tick),
            };
            if let Some(tick) = tick {
                if previous.is_some_and(|previous| previous > tick) {
                    return false;
                }
                previous = Some(tick);
            }
        }
        true
    }

    /// Drops every input, as a client whose link failed does.
    pub fn clear(&mut self) {
        self.inputs.clear();
        self.payloads.clear();
        self.unacknowledged = InputSeq::ZERO..InputSeq::ZERO;
    }

    /// Drops the inputs that take effect before `oldest`, which no rollback replays.
    pub fn prune(&mut self, oldest: Tick) {
        let cut = self.inputs.partition_point(|input| input.tick < oldest);
        let Some(last) = cut.checked_sub(1).map(|at| &self.inputs[at]) else {
            return;
        };
        let offset = last.payload.end;
        self.inputs.drain(..cut);
        self.payloads.drain(..offset);
        for input in &mut self.inputs {
            input.payload = input.payload.start - offset..input.payload.end - offset;
        }
    }
}

#[cfg(test)]
mod tests;
