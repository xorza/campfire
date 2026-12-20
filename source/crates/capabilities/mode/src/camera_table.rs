use campfire_common::Ticks;
use campfire_math::{Num, Vec3};
use campfire_sim::{MatchRate, StableId};
use serde::Deserialize;

use crate::match_camera::{CameraChange, CameraFacing, CameraPlace, CameraSpan, CameraSpot};

/// A change of the camera's as a script's table gives it: each part it changes, at most one way to
/// turn, and its times in milliseconds, each 0 when it gives none.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CameraTable {
    at: Option<SpotEntry>,
    yaw: Option<Num>,
    turn: Option<Num>,
    toward: Option<SpotEntry>,
    height: Option<Num>,
    tilt: Option<Num>,
    #[serde(default)]
    ms: u64,
    #[serde(default)]
    hold_ms: u64,
    #[serde(default)]
    ease_in_ms: u64,
    #[serde(default)]
    ease_out_ms: u64,
}

/// A spot as a table gives it: a unit's id, or a point.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum SpotEntry {
    Unit(i64),
    Point(Vec3),
}

impl CameraTable {
    /// The change the table gives at `rate`, its times rounded up to whole ticks; none for one that
    /// changes nothing, turns two ways, holds no unit in view, or eases for longer than it lasts,
    /// and for a point past the world's bound, an id of no unit, or a time too long to count.
    pub(crate) fn change(self, rate: MatchRate) -> Option<CameraChange> {
        let Self {
            at,
            yaw,
            turn,
            toward,
            height,
            tilt,
            ms,
            hold_ms,
            ease_in_ms,
            ease_out_ms,
        } = self;
        let place = match at {
            Some(spot) => Some(CameraPlace::Spot(spot.spot()?)),
            None => None,
        };
        let hold = rate.ticks(hold_ms)?;
        let facing = match (yaw, turn, toward) {
            (None, None, None) => None,
            (Some(yaw), None, None) => Some(CameraFacing::Yaw(yaw)),
            (None, Some(turn), None) => Some(CameraFacing::Turn(turn)),
            (None, None, Some(spot)) => Some(CameraFacing::Toward {
                spot: spot.spot()?,
                hold,
            }),
            _ => return None,
        };
        let holds_unit = matches!(
            facing,
            Some(CameraFacing::Toward {
                spot: CameraSpot::Unit(_),
                ..
            })
        );
        let changes = place.is_some() || facing.is_some() || height.is_some() || tilt.is_some();
        let fits = ease_in_ms.checked_add(ease_out_ms)? <= ms;
        if !changes || !fits || (hold_ms > 0 && !holds_unit) {
            return None;
        }
        // Two times that fit in a third may round up past it, so the first gives way.
        let lasts = rate.ticks(ms)?;
        let ease_out = rate.ticks(ease_out_ms)?;
        let ease_in = rate
            .ticks(ease_in_ms)?
            .min(Ticks::new(lasts.get() - ease_out.get()));
        Some(CameraChange {
            place,
            facing,
            height,
            tilt,
            span: CameraSpan {
                lasts,
                ease_in,
                ease_out,
            },
        })
    }
}

impl SpotEntry {
    fn spot(self) -> Option<CameraSpot> {
        match self {
            Self::Unit(id) => StableId::from_int(id).map(CameraSpot::Unit),
            Self::Point(at) => at.within_bound().then_some(CameraSpot::Point(at)),
        }
    }
}
