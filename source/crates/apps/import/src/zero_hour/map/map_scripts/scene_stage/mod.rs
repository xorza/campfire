//! The moves a map's scripts give the camera, as the engine's scene camera takes them
//! (campaign.md, A scene's camera is converted to meters and degrees).

use std::collections::BTreeMap;

use campfire_math::Num;
use campfire_units::Ground;
use serde::Serialize;

use crate::zero_hour::format::game_float;
use crate::zero_hour::format::ini::game_data_ini::GameDataIni;
use crate::zero_hour::format::map::map_script_list::map_script::MapScriptCall;
use crate::zero_hour::format::map::map_script_list::script_param::{ParamType, ScriptParam};
use crate::zero_hour::map::map_scripts::RunKind;

/// What the scripts of a map move its camera over: its ground, its waypoints, the first of each
/// name, and the heights of the game's camera.
#[derive(Debug, Default)]
pub(crate) struct SceneStage {
    ground: Ground,
    waypoints: Vec<StageWaypoint>,
    by_name: BTreeMap<String, usize>,
    /// `MaxCameraHeight`, over the ground, which a final zoom is a share of.
    most: f32,
    /// The height over the map's 0 that a zoom is a share of: `CameraHeight` over the ground the
    /// game's view starts at, of at most 120 (`W3DView::initHeightForMap`).
    base: f32,
}

/// A waypoint: its point of the engine's ground, and the place of the first one it links to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StageWaypoint {
    pub(crate) name: String,
    pub(crate) at: [Num; 2],
    pub(crate) next: Option<usize>,
}

/// A change of the camera's, as the mode's `move_camera` takes its table, each time in
/// milliseconds: where its pivot goes, one of the point it then sees, the yaw and the turn, in
/// degrees, its eye's height over the map's 0, and its tilt, the original's pitch.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub(crate) struct CameraEntry {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) at: Option<[Num; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) toward: Option<[Num; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) yaw: Option<Num>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) turn: Option<Num>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) height: Option<Num>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) tilt: Option<Num>,
    pub(crate) ms: i64,
    #[serde(skip_serializing_if = "Self::is_none")]
    pub(crate) hold_ms: i64,
    #[serde(skip_serializing_if = "Self::is_none")]
    pub(crate) ease_in_ms: i64,
    #[serde(skip_serializing_if = "Self::is_none")]
    pub(crate) ease_out_ms: i64,
}

/// What an action of a script's list does to the camera.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SceneCall {
    /// An action that gives it no move of its own.
    Other,
    Move(Box<CameraEntry>),
    /// A move of a waypoint the map lacks, by its name, which does nothing.
    Lost(String),
    /// A change of the move before it in the list, which holds it.
    Folded,
    /// A change of a move, with none before it in the list that it changes.
    Alone,
}

/// The last call of a list that moved or turned the camera, for those that change it after: its
/// place, where it takes the camera, none for a turn, and how long it lasts, a hold's time with it.
#[derive(Debug, Clone, Copy)]
struct LastMove {
    place: usize,
    to: Option<[Num; 2]>,
    ms: i64,
}

/// The parameters of a call, by their places, none where one is of another type.
#[derive(Debug, Clone, Copy)]
struct CameraParams<'a>(&'a [ScriptParam]);

impl SceneStage {
    /// The kinds of the camera's moves, and the types of their parameters.
    pub(crate) const MOVES: [RunKind; 15] = {
        use ParamType::{Boolean, Percent, Real, Unit, Waypoint};
        const fn kind(name: &'static str, params: &'static [ParamType]) -> RunKind {
            RunKind { name, params }
        }
        const TIMES: &[ParamType] = &[Waypoint, Real, Real, Real, Real];
        const OF_SHARE: &[ParamType] = &[Real, Real, Real, Real];
        const AT_END: &[ParamType] = &[Real, Percent, Percent];
        [
            kind("setup_camera", &[Waypoint, Real, Real, Waypoint]),
            kind("move_camera_to", TIMES),
            kind("move_camera_along_waypoint_path", TIMES),
            kind("reset_camera", &[Waypoint, Real, Real, Real]),
            kind("rotate_camera", OF_SHARE),
            kind(
                "camera_look_toward_waypoint",
                &[Waypoint, Real, Real, Real, Boolean],
            ),
            kind(Self::WATCH, &[Unit, Real, Real, Real, Real]),
            kind("zoom_camera", OF_SHARE),
            kind("pitch_camera", OF_SHARE),
            kind("camera_motion_blur_jump", &[Waypoint, Boolean]),
            kind("camera_mod_look_toward", &[Waypoint]),
            kind("camera_mod_final_look_toward", &[Waypoint]),
            kind(Self::FREEZE, &[]),
            kind("camera_mod_set_final_zoom", AT_END),
            kind("camera_mod_set_final_pitch", AT_END),
        ]
    };

    /// The action that turns the camera toward a unit, whose first parameter its move keeps.
    pub(crate) const WATCH: &str = "camera_look_toward_object";

    /// The action that keeps the camera's facing over the move before it, as a move here keeps it.
    const FREEZE: &str = "camera_mod_freeze_angle";

    /// The waypoint a match starts its camera over.
    const START: &str = "InitialCameraPosition";

    /// The most height of the ground the game's view starts at that a zoom counts from
    /// (`MAX_GROUND_LEVEL`).
    const START_GROUND_MOST: f32 = 120.0;

    /// How far from a point the ground around it is read, on each diagonal (`TERRAIN_SAMPLE_SIZE`).
    const AROUND: i64 = 40;

    /// The stage of `ground` and `waypoints`, whose `next` are places among them, of the camera of
    /// `data`.
    pub(crate) fn new(ground: Ground, waypoints: Vec<StageWaypoint>, data: &GameDataIni) -> Self {
        let mut by_name = BTreeMap::new();
        for (at, waypoint) in waypoints.iter().enumerate() {
            by_name.entry(waypoint.name.clone()).or_insert(at);
        }
        let mut stage = Self {
            ground,
            waypoints,
            by_name,
            most: data.max_camera_height,
            base: 0.0,
        };
        // Of no such waypoint, the game starts its view at (50, 50).
        let start = stage.start().unwrap_or([Num::int(50), Num::int(-50)]);
        let ground = game_float::of_num(stage.ground.height(start[0], start[1]));
        stage.base = ground.min(Self::START_GROUND_MOST) + data.camera_height;
        stage
    }

    /// Where a match starts its camera, none on a map that names no such place.
    pub(crate) fn start(&self) -> Option<[Num; 2]> {
        self.waypoint(Self::START).map(|waypoint| waypoint.at)
    }

    /// What each of `calls`, an action list of a script, does to the camera, as the game's actions
    /// of one script run in one frame: a change of a move joins the move before it, whose whole
    /// time is then left.
    pub(crate) fn calls(&self, calls: &[MapScriptCall]) -> Vec<SceneCall> {
        let mut scene = vec![SceneCall::Other; calls.len()];
        let mut last: Option<LastMove> = None;
        for (place, call) in calls.iter().enumerate() {
            let kind = call.kind.to_ascii_lowercase();
            if !Self::MOVES.iter().any(|of| of.name == kind) {
                continue;
            }
            let params = CameraParams(&call.params);
            let named = [0, 3].map(|at| params.text(at));
            let lost = (named.into_iter().flatten()).find(|name| self.waypoint(name).is_none());
            if let Some(name) = lost {
                scene[place] = SceneCall::Lost(name.to_owned());
                continue;
            }
            if let Some(toward) = Self::looks(&kind).then(|| self.point(params, 0)).flatten() {
                scene[place] = match last {
                    Some(LastMove {
                        place, to: Some(_), ..
                    }) => {
                        if let SceneCall::Move(moved) = &mut scene[place] {
                            moved.toward = Some(toward);
                        }
                        SceneCall::Folded
                    }
                    _ => SceneCall::Alone,
                };
                continue;
            }
            if kind == Self::FREEZE {
                let moves = last.is_some_and(|last| last.to.is_some());
                scene[place] = if moves {
                    SceneCall::Folded
                } else {
                    SceneCall::Alone
                };
                continue;
            }
            scene[place] = self
                .moved(&kind, params, last)
                .map_or(SceneCall::Alone, |entry| SceneCall::Move(Box::new(entry)));
            if let SceneCall::Move(entry) = &scene[place] {
                let moves = entry.at.is_some() || entry.toward.is_some() || entry.turn.is_some();
                if moves || kind == Self::WATCH {
                    last = Some(LastMove {
                        place,
                        to: entry.at,
                        ms: entry.ms + entry.hold_ms,
                    });
                }
            }
        }
        scene
    }

    /// Whether `kind` changes where the move before it looks in the end.
    fn looks(kind: &str) -> bool {
        matches!(
            kind,
            "camera_mod_look_toward" | "camera_mod_final_look_toward"
        )
    }

    /// The move of `kind` of `params`, after `last` in its list; none for one of other parameters
    /// than its kind's, one that changes a move when none is under way, or a path of more than one
    /// leg.
    fn moved(
        &self,
        kind: &str,
        params: CameraParams<'_>,
        last: Option<LastMove>,
    ) -> Option<CameraEntry> {
        let entry = match kind {
            "setup_camera" => {
                let at = self.point(params, 0)?;
                CameraEntry {
                    at: Some(at),
                    toward: Some(self.point(params, 3)?),
                    height: Some(self.final_height(at, params.real(1)?)?),
                    tilt: Some(game_float::to_num(params.real(2)?).ok()?),
                    ..CameraEntry::default()
                }
            }
            "move_camera_to" => CameraEntry {
                at: Some(self.point(params, 0)?),
                ..params.times(1, 3)?
            },
            "move_camera_along_waypoint_path" => CameraEntry {
                at: Some(self.path_end(params)?),
                ..params.times(1, 3)?
            },
            "reset_camera" => {
                let at = self.point(params, 0)?;
                CameraEntry {
                    at: Some(at),
                    yaw: Some(Num::ZERO),
                    height: Some(self.final_height(at, 1.0)?),
                    tilt: Some(Num::ONE),
                    ..params.times(1, 2)?
                }
            }
            "rotate_camera" => CameraEntry {
                turn: Some(game_float::to_num(params.real(0)? * 360.0).ok()?),
                ..params.times(1, 2)?
            },
            // Its turn the other way round is the short one wherever a map of the game's asks for
            // it, as the engine turns.
            "camera_look_toward_waypoint" => CameraEntry {
                toward: Some(self.point(params, 0)?),
                ..params.times(1, 2)?
            },
            Self::WATCH => CameraEntry {
                hold_ms: CameraParams::ms(params.real(2)?),
                ..params.times(1, 3)?
            },
            "zoom_camera" => CameraEntry {
                height: Some(game_float::to_num(params.real(0)? * self.base).ok()?),
                ..params.times(1, 2)?
            },
            "pitch_camera" => CameraEntry {
                tilt: Some(game_float::to_num(params.real(0)?).ok()?),
                ..params.times(1, 2)?
            },
            "camera_motion_blur_jump" => CameraEntry {
                at: Some(self.point(params, 0)?),
                ..CameraEntry::default()
            },
            "camera_mod_set_final_zoom" => {
                let last = last?;
                CameraEntry {
                    height: Some(self.final_height(last.to?, params.real(0)?)?),
                    ..params.shares(last.ms)?
                }
            }
            "camera_mod_set_final_pitch" => CameraEntry {
                tilt: Some(game_float::to_num(params.real(0)?).ok()?),
                ..params.shares(last?.ms)?
            },
            _ => return None,
        };
        Some(entry)
    }

    fn waypoint(&self, name: &str) -> Option<&StageWaypoint> {
        self.by_name.get(name).map(|&at| &self.waypoints[at])
    }

    /// The point of the waypoint the parameter at `at` names.
    fn point(&self, params: CameraParams<'_>, at: usize) -> Option<[Num; 2]> {
        self.waypoint(params.text(at)?).map(|waypoint| waypoint.at)
    }

    /// Where a path from its first waypoint ends, its camera standing over that one, as every
    /// scene of the game's that follows one sets it up: the one waypoint it links on to; none for a
    /// path of more.
    fn path_end(&self, params: CameraParams<'_>) -> Option<[Num; 2]> {
        let next = &self.waypoints[self.waypoint(params.text(0)?)?.next?];
        next.next.is_none().then_some(next.at)
    }

    /// The height over the map's 0 of a final zoom of `share` over `at`: its share of the highest
    /// ground there and around, and the camera's most height over it (`W3DView::getMaxZoom`).
    fn final_height(&self, at: [Num; 2], share: f32) -> Option<Num> {
        let away = Num::int(Self::AROUND);
        let [x, z] = at;
        let around = [
            [x, z],
            [x + away, z + away],
            [x + away, z - away],
            [x - away, z + away],
            [x - away, z - away],
        ];
        let highest = around
            .map(|[x, z]| self.ground.height(x, z))
            .into_iter()
            .max()?;
        game_float::to_num(share * (game_float::of_num(highest) + self.most)).ok()
    }
}

impl CameraEntry {
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "serde's skip takes a reference"
    )]
    const fn is_none(ms: &i64) -> bool {
        *ms == 0
    }
}

impl<'a> CameraParams<'a> {
    /// The text of the waypoint at `at`.
    fn text(self, at: usize) -> Option<&'a str> {
        match self.0.get(at)? {
            ScriptParam::Value {
                kind: ParamType::Waypoint,
                text,
                ..
            } => Some(text),
            _ => None,
        }
    }

    fn real(self, at: usize) -> Option<f32> {
        match self.0.get(at)? {
            ScriptParam::Value {
                kind: ParamType::Real | ParamType::Percent,
                real,
                ..
            } => Some(*real),
            _ => None,
        }
    }

    /// `seconds` in the whole milliseconds the game counts them in, none below 0.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a time is cut to whole milliseconds, and one past an `i64` held to it"
    )]
    fn ms(seconds: f32) -> i64 {
        ((seconds * 1000.0) as i64).max(0)
    }

    /// The times of a move whose seconds are at `lasts`, and whose ease in and ease out are from
    /// `eases` on.
    fn times(self, lasts: usize, eases: usize) -> Option<CameraEntry> {
        let ms = Self::ms(self.real(lasts)?);
        let [ease_in, ease_out] = [eases, eases + 1].map(|at| self.real(at).map(Self::ms));
        Some(Self::eased(ms, ease_in?, ease_out?))
    }

    /// The times of a change of a move of `ms`, whose eases are the shares of it at 1 and 2.
    fn shares(self, ms: i64) -> Option<CameraEntry> {
        let [ease_in, ease_out] = [1, 2].map(|at| {
            self.real(at)
                .map(|share| Self::ms(share * ms as f32 / 1000.0))
        });
        Some(Self::eased(ms, ease_in?, ease_out?))
    }

    /// A change of no part over `ms`, its eases within it, the first giving way to the last
    /// (`ParabolicEase::setEaseTimes`).
    fn eased(ms: i64, ease_in: i64, ease_out: i64) -> CameraEntry {
        let ease_out_ms = ease_out.min(ms);
        CameraEntry {
            ms,
            ease_in_ms: ease_in.min(ms - ease_out_ms),
            ease_out_ms,
            ..CameraEntry::default()
        }
    }
}

#[cfg(test)]
mod tests;
