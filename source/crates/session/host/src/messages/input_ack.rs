use campfire_common::Tick;
use campfire_protocol::InputSeq;
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};

/// Tells a player where the inputs of a packet the server logged take effect, as Gambetta's
/// client-side prediction has the server acknowledge each input it processed: from the input of
/// seq `first` on, the tick each applies in, as every input the log takes applies
/// (05-protocol-spec.md, A late input applies at the next tick). The client replays each in that
/// tick, so a rollback predicts its own inputs
/// where the server applied them, not where it stamped them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct InputAck {
    pub first: InputSeq,
    pub applied: Vec<Tick>,
}

/// What a peer sends is untrusted, so an ack whose ticks go back fails to decode: the client's
/// list of its inputs keeps their ticks in order. Its first seq decodes within `InputSeq::LIMIT`,
/// so the seqs of the inputs a message holds after it stay within a `u64`.
impl<'de> Deserialize<'de> for InputAck {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Fields {
            first: InputSeq,
            applied: Vec<Tick>,
        }
        let Fields { first, applied } = Fields::deserialize(deserializer)?;
        if !applied.is_sorted() {
            return Err(D::Error::custom("an ack's ticks in order"));
        }
        Ok(Self { first, applied })
    }
}

impl InputAck {
    /// Makes it the acknowledgment of the inputs from seq `first` on, as the log placed them, in
    /// its own buffer, which a server keeps from ack to ack.
    pub fn fill(&mut self, first: InputSeq, applied: &[Tick]) {
        self.first = first;
        self.applied.clear();
        self.applied.extend_from_slice(applied);
    }
}

#[cfg(test)]
mod tests {
    use campfire_codec::Binary;

    use super::*;

    #[test]
    fn an_ack_decodes_only_of_a_seq_within_its_limit_and_ticks_in_order() {
        let ack = |first, ticks: &[u64]| InputAck {
            first,
            applied: ticks.iter().copied().map(Tick::new).collect(),
        };
        let decoded = |ack: &InputAck| Binary::decode::<InputAck>(&Binary::encode(ack)).ok();
        // Ticks that never decrease read back.
        let seven = InputSeq::new(7);
        let kept = ack(seven, &[3, 3, 5]);
        assert_eq!(decoded(&kept), Some(kept.clone()));
        // A tick before the one ahead of it, and a first seq past the last a reader takes, 2⁶²,
        // are refused; that last seq itself is not.
        assert_eq!(decoded(&ack(seven, &[5, 4])), None);
        assert_eq!(decoded(&ack(InputSeq::LIMIT.next(), &[1])), None);
        let last = ack(InputSeq::LIMIT, &[1]);
        assert_eq!(decoded(&last), Some(last.clone()));
    }
}
