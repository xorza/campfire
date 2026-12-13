use campfire_math::Num;

use crate::zero_hour::format::game_float;
use crate::zero_hour::format::ini::object_ini::ini_object::IniObject;
use crate::zero_hour::loss::power_drop_cause::PowerDropCause;
use crate::zero_hour::rules::game_time;

/// A ping's area, as its scan converts it (09-zero-hour.md, A ping is a scan): its object's
/// clearing range, and the milliseconds an area that sees all of it reveals as many cells for as
/// long, summed, as the ping's range that grows and shrinks does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PingScan {
    pub(crate) range: Num,
    pub(crate) duration_ms: u64,
}

impl PingScan {
    /// The scan of `object`, of a `DynamicShroudClearingRangeUpdate` and a clearing range above 0.
    /// Over a disc of radius `R`, a cell at `u · R` from its center is revealed from when a range
    /// that grows from 0 over `G` reaches it, `u · G` after its grow delay, to when one that
    /// shrinks from the shrink delay `D` over `S` leaves it, `(1 − u) · S` after `D`, or to the
    /// object's deletion at `L`, whichever is first. Weighed by the ring's share of the disc,
    /// `2u du`, the grow takes `⅔ G` from each cell, and with `c = min(L − D, S)` and
    /// `a = 1 − c / S`, the shrink gives `c · a² + S · (⅓ − a² + ⅔ a³)`, `S / 3` with no
    /// deletion before its end. An error for no such module or range, a range that does not grow
    /// whole before it shrinks, one that shrinks to above 0, or a deletion before the shrink.
    pub(crate) fn of(object: &IniObject) -> Result<Self, PowerDropCause> {
        let change = object.shroud_change().ok_or(PowerDropCause::NoMarker)?;
        let range = object.sight_range();
        if range <= 0.0 {
            return Err(PowerDropCause::NoMarker);
        }
        let range = game_float::to_num(range).map_err(|_| PowerDropCause::Scan)?;
        let times = [
            change.grow_delay_ms,
            change.grow_ms,
            change.shrink_delay_ms,
            change.shrink_ms,
        ];
        let [grow_delay, grow, delay, shrink] = times.map(f64::from);
        let deleted = object.deletion_ms().map(|[least, _]| f64::from(least));
        let whole = grow_delay + grow <= delay;
        let kept = deleted.is_none_or(|deleted| deleted >= delay);
        if change.final_range != 0.0 || !whole || !kept || times.iter().any(|&ms| ms < 0.0) {
            return Err(PowerDropCause::Scan);
        }
        let held = delay - grow_delay - grow * 2.0 / 3.0;
        let shrunk = if shrink == 0.0 {
            0.0
        } else {
            let cut = deleted.map_or(shrink, |deleted| (deleted - delay).min(shrink));
            let left = 1.0 - cut / shrink;
            cut * left * left + shrink * (1.0 / 3.0 - left * left + left * left * left * 2.0 / 3.0)
        };
        #[expect(
            clippy::cast_possible_truncation,
            reason = "the game keeps its times in `f32`, which `of_duration` takes"
        )]
        let ms = (held + shrunk) as f32;
        let duration_ms = game_time::of_duration(ms).map_err(|_| PowerDropCause::Scan)?;
        Ok(Self { range, duration_ms })
    }
}

#[cfg(test)]
mod tests;
