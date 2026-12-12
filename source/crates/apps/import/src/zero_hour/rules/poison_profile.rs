use std::collections::BTreeMap;

use crate::zero_hour::format::ini::object_ini::ObjectIni;
use crate::zero_hour::format::ini::object_ini::ini_object::IniObject;
use crate::zero_hour::rules::game_time;

/// How a poisoned unit takes its poison, as most of the objects of a `PoisonedBehavior` give it:
/// how often it hurts and how long it lasts, in milliseconds of whole frames
/// (streams-fire-and-poison.md, A poison is its hit's modifier).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PoisonProfile {
    pub(crate) interval_ms: u64,
    pub(crate) duration_ms: u64,
}

impl PoisonProfile {
    /// The times most of `objects`' `PoisonedBehavior`s give, the least of a tie; none for a game
    /// of no poisoned object, or of times of no whole frame or of a poison that never hurts.
    pub(crate) fn of(objects: &ObjectIni) -> Option<Self> {
        let mut counts = BTreeMap::<[u64; 2], usize>::new();
        for poisoned in objects.objects().filter_map(IniObject::poisoned) {
            let times = [poisoned.interval_ms, poisoned.duration_ms].map(game_time::of_duration);
            if let [Ok(interval_ms), Ok(duration_ms)] = times {
                *counts.entry([interval_ms, duration_ms]).or_default() += 1;
            }
        }
        // Of a tie, `max_by_key` takes the last, so the reversed order takes the least times.
        let (&[interval_ms, duration_ms], _) =
            counts.iter().rev().max_by_key(|&(_, &count)| count)?;
        (interval_ms > 0).then_some(Self {
            interval_ms,
            duration_ms,
        })
    }
}
